//! **`buz1scn1`'s mesa about a hundred metres tall, and one surface where
//! two of its top's sheets coincide** (wave 5, W12; `mercs_app::buz1_mesa`).
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration buz1_mesa:: -- --ignored --nocapture
//! ```
//!
//! Every comparison is the default world against the same world with the
//! mesa authored (`Mesa::Authored`) and its overlaps drawn as authored
//! (`Overlaps::Authored`), the footings' table settled in both, so the two
//! differ by W12's two changes alone.

use std::collections::{BTreeMap, HashMap};

use crate::common::{archive, stand_ins};
use mercs_app::buz1_mesa::{DROP, LOWERED_TOP, Mesa, ON_TOP, Overlaps, PATHS, SHEETS};
use mercs_app::geometry::measure_actors;
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::{AssembleOptions, Footings};
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_terrain::{Features, MaskInputs, Recipe, Relief, ReliefParams};

/// The world with W12's two changes undone: the mesa as authored, both
/// faces drawn where two sheets coincide.
fn tall() -> AssembleOptions {
    AssembleOptions {
        buz1_mesa: Mesa::Authored,
        buz1_overlaps: Overlaps::Authored,
        ..AssembleOptions::default()
    }
}

/// The world with W14's mends undone: the mesa lowered as W12 built it.
fn w12() -> AssembleOptions {
    AssembleOptions {
        buz1_mesa: Mesa::Lowered,
        ..AssembleOptions::default()
    }
}

struct Mission {
    runtime: MissionRuntime,
    statics: Vec<assembly::PlacedStatic>,
    world: MissionWorld,
    chassis: Vec<String>,
}

/// `name`'s runtime over a world built with `options`, installed.
fn mission(bytes: &[u8], name: &str, options: AssembleOptions) -> Mission {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .unwrap_or_else(|| panic!("{name} assembles"));
    measure_actors(bytes, &mut runtime, &report);
    let world = world::assemble_with(bytes, &closure, options);
    world.install(&mut runtime, &report.statics);
    Mission {
        runtime,
        statics: report.statics,
        world,
        chassis: report.actor_chassis,
    }
}

const RESOURCE: &str = "BUZ1ARE1";

/// Every corner of `(resource, key)`'s drawn faces.
fn corners(world: &MissionWorld, resource: &str, key: i16) -> Vec<[f32; 3]> {
    let Some(range) = world.placement_faces.get(&(resource.to_owned(), key)) else {
        return Vec::new();
    };
    world.faces[range.clone()]
        .iter()
        .flat_map(|f| f.positions[..f.corners].iter().map(|c| [c.x, c.y, c.z]))
        .collect()
}

/// The slope in degrees of each of `(RESOURCE, key)`'s drawn faces that
/// reaches below the top (a wall's), in order.
fn wall_slopes(world: &MissionWorld, key: i16, top: f32) -> Vec<f32> {
    let Some(range) = world.placement_faces.get(&(RESOURCE.to_owned(), key)) else {
        return Vec::new();
    };
    world.faces[range.clone()]
        .iter()
        .filter(|f| f.positions[..f.corners].iter().any(|c| c.y < top - 2_000.0))
        .filter_map(|f| {
            let n = f.normal()?;
            let length = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
            (length > 0.0).then(|| (n.y.abs() / length).clamp(0.0, 1.0).acos().to_degrees())
        })
        .collect()
}

/// **The mesa comes down to 100 m and everything of the play with it**:
/// its five sheets' tops at 10,000 (the pits keeping their depth), their
/// walls cliffs still (every wall face's slope within 18 degrees of its
/// authored one, none under 60), the foot on the floor and drawn in;
/// the top's support; every placement on the top and everything hung from
/// it by exactly the drop (the headquarters and the power supply after
/// their footings, both happening: flush on the lowered top), nothing else
/// of the scene; the seven paths' points; every marker; the player and the
/// four class 2 craft, whose held height comes down with them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
#[allow(clippy::too_many_lines)]
fn buz1s_mesa_comes_down_with_everything_on_it() {
    let bytes = archive();
    // W12's lowered mesa: W14's mends (the default) are measured against
    // it by `buz1s_west_wall_closes_its_pits_clean_and_its_runway_settles`.
    let low = mission(&bytes, "buz1scn1", w12());
    let high = mission(&bytes, "buz1scn1", tall());
    let drop = DROP as f32;
    assert!(low.world.buz1_mesa.lowered && !high.world.buz1_mesa.lowered);
    println!(
        "lowered: {} placements, {} wall and {} top vertices, paths {:?}",
        low.world.buz1_mesa.moved.len(),
        low.world.buz1_mesa.walls,
        low.world.buz1_mesa.top,
        low.world.buz1_mesa.paths
    );

    // The sheets.
    let mut foot_in = 0.0f32;
    for sheet in &SHEETS {
        let (a, b) = (
            corners(&high.world, RESOURCE, sheet.key),
            corners(&low.world, RESOURCE, sheet.key),
        );
        let levels = |c: &[[f32; 3]], above: f32| {
            let mut y: Vec<i32> = c
                .iter()
                .filter(|p| p[1] >= above)
                .map(|p| p[1].round() as i32)
                .collect();
            y.sort_unstable();
            y.dedup();
            y
        };
        let top_a = levels(&a, 180_000.0);
        let top_b = levels(&b, 9_000.0);
        println!(
            "{} #{}: top levels {top_a:?} -> {top_b:?}",
            sheet.poly, sheet.key
        );
        assert_eq!(top_a.last(), Some(&185_904));
        assert_eq!(top_b.last(), Some(&LOWERED_TOP));
        assert_eq!(
            top_a.iter().map(|y| y - DROP).collect::<Vec<_>>(),
            top_b,
            "{}: the top and its pits come down by the drop",
            sheet.poly
        );
        let low_a = a.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let low_b = b.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        if low_a == 0.0 {
            assert_eq!(low_b, 0.0, "{}: the foot stays on the floor", sheet.poly);
            // How far the foot came in: each authored foot corner to the
            // nearest lowered one.
            for p in a.iter().filter(|p| p[1] == 0.0) {
                let nearest = b
                    .iter()
                    .filter(|q| q[1] == 0.0)
                    .map(|q| (q[0] - p[0]).hypot(q[2] - p[2]))
                    .fold(f32::MAX, f32::min);
                foot_in = foot_in.max(nearest);
            }
        }
        let (sa, sb) = (
            wall_slopes(&high.world, sheet.key, 185_904.0),
            wall_slopes(&low.world, sheet.key, LOWERED_TOP as f32),
        );
        assert_eq!(sa.len(), sb.len(), "{}: the same walls", sheet.poly);
        if !sa.is_empty() {
            let worst = sa
                .iter()
                .zip(&sb)
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f32, f32::max);
            let (min_a, min_b) = (
                sa.iter().copied().fold(f32::MAX, f32::min),
                sb.iter().copied().fold(f32::MAX, f32::min),
            );
            println!(
                "  {} wall faces: slopes {min_a:.1}..{:.1} -> {min_b:.1}..{:.1} degrees, the most one moved {worst:.1}",
                sa.len(),
                sa.iter().copied().fold(0.0f32, f32::max),
                sb.iter().copied().fold(0.0f32, f32::max)
            );
            assert!(
                min_b >= 60.0,
                "{}: a wall laid back to {min_b:.1}",
                sheet.poly
            );
            assert!(
                worst <= 18.0,
                "{}: a wall face moved {worst:.1}",
                sheet.poly
            );
        }
    }
    println!("the foot came in by up to {:.0} m", foot_in / 100.0);
    assert!(foot_in > 0.0 && foot_in <= 46_500.0, "{foot_in}");

    // The top's support, under the player's start.
    let start = high.runtime.pilots[0].mech.position;
    let (sa, sb) = (
        high.runtime
            .support
            .height_below(start.x, start.z, 190_000.0),
        low.runtime.support.height_below(start.x, start.z, 15_000.0),
    );
    println!(
        "support under the start ({:.0}, {:.0}): {sa} -> {sb}",
        start.x, start.z
    );
    assert_eq!(sa, 185_904.0);
    assert_eq!(sb, LOWERED_TOP as f32);

    // Placements: the table's and their subtrees by the drop, nothing else.
    // Each one's recorded shift is its whole move from the authored frame:
    // the footing first (the headquarters, #0, #1 and its wreck #5, 199;
    // the power supply, #8, #10 and its wreck #9, 196), then the drop.
    let moved: HashMap<i16, f32> = low
        .world
        .buz1_mesa
        .moved
        .iter()
        .map(|m| (m.key, m.shift[1]))
        .collect();
    let footing = |key: i16| match key {
        0 | 1 | 5 => 199.0,
        8..=10 => 196.0,
        _ => 0.0,
    };
    for key in ON_TOP.iter().map(|e| e.key).chain([5, 9, 14, 19, 20]) {
        assert_eq!(
            moved.get(&key),
            Some(&(-drop - footing(key))),
            "#{key}, its parent's or its own"
        );
    }
    assert_eq!(moved.len(), ON_TOP.len() + 5);
    for (pair, a) in &high.world.placement_origins {
        let b = low.world.placement_origins[pair];
        if pair.0 == RESOURCE && moved.contains_key(&pair.1) {
            assert_eq!([b[0], b[1] + drop, b[2]], *a, "{pair:?}");
        } else {
            assert_eq!(b, *a, "{pair:?} stays");
        }
    }
    // The headquarters and the power supply: settled, then lowered.
    let hq = low.world.placement_origins[&(RESOURCE.to_owned(), 1)];
    let ps = low.world.placement_origins[&(RESOURCE.to_owned(), 10)];
    println!("headquarters at y {}, power supply at y {}", hq[1], ps[1]);
    assert_eq!(hq[1], 186_103.0 - 199.0 - drop);
    assert_eq!(hq[1], LOWERED_TOP as f32, "flush on the lowered top");
    assert_eq!(ps[1], 186_103.0 - 196.0 - drop);
    let unsettled = mission(
        &bytes,
        "buz1scn1",
        AssembleOptions {
            settle_structures: Footings::Authored,
            ..AssembleOptions::default()
        },
    );
    let hq_up = unsettled.world.placement_origins[&(RESOURCE.to_owned(), 1)];
    assert_eq!(hq_up[1], 186_103.0 - drop, "lowered without the footing");
    // The statics follow their placements.
    for (s, h) in low.statics.iter().zip(&high.statics) {
        let (a, b) = (
            high.runtime.world.position(h.handle).expect("placed"),
            low.runtime.world.position(s.handle).expect("placed"),
        );
        if s.resource == RESOURCE && moved.contains_key(&s.placement_key) {
            assert_eq!((b.x, b.y + drop, b.z), (a.x, a.y, a.z), "{}", s.name);
        } else {
            assert_eq!(b, a, "{} {}#{} stays", s.name, s.resource, s.placement_key);
        }
    }

    // The paths.
    assert_eq!(low.world.buz1_mesa.paths.len(), PATHS.len());
    for (a, b) in high.world.path_tasks.iter().zip(&low.world.path_tasks) {
        assert_eq!(a.resource, b.resource);
        let lowered = PATHS
            .iter()
            .any(|(r, _)| r.eq_ignore_ascii_case(&a.resource));
        for (p, q) in a.points.iter().zip(&b.points) {
            let expect = if lowered {
                p.position[1] - drop
            } else {
                p.position[1]
            };
            assert_eq!(
                [q.position[0], q.position[1], q.position[2]],
                [p.position[0], expect, p.position[2]],
                "{}",
                a.resource
            );
        }
        if lowered {
            let ys: Vec<f32> = b.points.iter().map(|p| p.position[1]).collect();
            println!("{} path y {ys:?}", b.resource);
        }
    }

    // The markers, all nine.
    assert_eq!(high.runtime.world.markers.len(), 9);
    assert_eq!(
        high.runtime.world.markers.len(),
        low.runtime.world.markers.len()
    );
    for slot in 0..high.runtime.world.markers.len() as i32 {
        let (a, b) = (
            high.runtime.world.markers.get(slot).expect("a marker"),
            low.runtime.world.markers.get(slot).expect("a marker"),
        );
        let name = String::from_utf8_lossy(&a.name)
            .trim_end_matches('\0')
            .to_owned();
        println!(
            "marker {slot} {name:?}: ({:.0}, {:.0}, {:.0}) -> y {:.0}",
            a.position.x, a.position.y, a.position.z, b.position.y
        );
        assert_eq!(b.position.y, a.position.y - drop, "{name}");
        assert_eq!((b.position.x, b.position.z), (a.position.x, a.position.z));
    }

    // The actors: the player on the top, the class 2 craft and their held
    // height.
    let (pa, pb) = (
        high.runtime.pilots[0].mech.position,
        low.runtime.pilots[0].mech.position,
    );
    println!("player: y {} -> {}", pa.y, pb.y);
    assert_eq!(pb.y, pa.y - drop);
    let mut craft = 0;
    for (a, b) in high.runtime.ai.iter().zip(&low.runtime.ai) {
        assert_eq!(b.mech.position.y, a.mech.position.y - drop);
        if a.mech.spec.actor_class == 2 {
            craft += 1;
            assert_eq!(a.mech.spec.vertical_extent, 195_000.0);
            assert_eq!(b.mech.spec.vertical_extent, 195_000.0 - drop);
            assert_eq!(b.mech.spec.rest_height, a.mech.spec.rest_height - drop);
            println!(
                "{}: held at {} over the floor ({} over the top), was {} ({} over the top)",
                low.chassis.get(b.actor_index).cloned().unwrap_or_default(),
                b.mech.spec.rest_height,
                b.mech.spec.rest_height - LOWERED_TOP as f32,
                a.mech.spec.rest_height,
                a.mech.spec.rest_height - 185_904.0
            );
        }
    }
    assert_eq!(craft, 4, "the four AIRCRFTQ");
}

/// A point in a triangle's `(x, z)` shadow.
fn inside(t: &[[f32; 3]; 3], x: f32, z: f32) -> bool {
    let [a, b, c] = t;
    let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if d.abs() < 1e-6 {
        return false;
    }
    let u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
    let v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
    let w = 1.0 - u - v;
    u >= 0.0 && v >= 0.0 && w >= 0.0
}

/// The top's upward drawn faces of each sheet, fanned into triangles.
fn top_triangles(world: &MissionWorld, top: f32) -> Vec<Vec<[[f32; 3]; 3]>> {
    SHEETS
        .iter()
        .map(|sheet| {
            let range = world.placement_faces[&(RESOURCE.to_owned(), sheet.key)].clone();
            world.faces[range]
                .iter()
                .filter(|f| {
                    f.positions[..f.corners]
                        .iter()
                        .all(|c| (c.y - top).abs() < 0.5)
                        && f.normal().is_some_and(|n| n.y > 0.0)
                })
                .flat_map(|f| {
                    let p: Vec<[f32; 3]> = f.positions[..f.corners]
                        .iter()
                        .map(|c| [c.x, c.y, c.z])
                        .collect();
                    (1..p.len() - 1)
                        .map(|k| [p[0], p[k], p[k + 1]])
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .collect()
}

/// **One surface where two sheets coincide on the top** (a correction,
/// drawing only): sampled on a 2.5 m grid over the top, the points two
/// sheets' upward faces both cover (the four overlaps, about 7,030 m2) go to
/// none, and the points any face covers are the same with the cut as
/// without (no hole); what the faces no longer draw is the overlaps' area;
/// the support and the colliders are those of the faces drawn twice. The
/// tall mesa takes the same cut.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn buz1s_top_draws_one_surface_where_two_sheets_coincide() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "buz1scn1");
    for (mesa, top) in [
        (Mesa::Lowered, LOWERED_TOP as f32),
        (Mesa::Authored, 185_904.0),
    ] {
        let base = AssembleOptions {
            buz1_mesa: mesa,
            ..AssembleOptions::default()
        };
        let one = world::assemble_with(&bytes, &closure, base);
        let both = world::assemble_with(
            &bytes,
            &closure,
            AssembleOptions {
                buz1_overlaps: Overlaps::Authored,
                ..base
            },
        );
        let applied = &one.buz1_mesa;
        println!(
            "{mesa:?}: {} faces cut into {} pieces, {:.1} m2 no longer drawn twice",
            applied.clipped, applied.pieces, applied.hidden_m2
        );
        assert_eq!(both.buz1_mesa.clipped, 0);
        assert!(
            (6_950.0..=7_150.0).contains(&applied.hidden_m2),
            "{:.1}",
            applied.hidden_m2
        );
        // Collision as it was.
        assert_eq!(one.scenery_polygons, both.scenery_polygons);
        assert_eq!(one.scenery, both.scenery);
        assert_eq!(one.triangles.len(), both.triangles.len());
        // Coverage.
        let (t1, t2) = (top_triangles(&one, top), top_triangles(&both, top));
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for t in t2.iter().flatten().flatten() {
            lo = [lo[0].min(t[0]), lo[1].min(t[2])];
            hi = [hi[0].max(t[0]), hi[1].max(t[2])];
        }
        let step = 250.0f32;
        let count = |sheets: &[Vec<[[f32; 3]; 3]>]| {
            let (mut any, mut twice) = (0usize, BTreeMap::<(usize, usize), usize>::new());
            let mut x = lo[0] + step / 2.0;
            while x < hi[0] {
                let mut z = lo[1] + step / 2.0;
                while z < hi[1] {
                    let covering: Vec<usize> = sheets
                        .iter()
                        .enumerate()
                        .filter(|(_, ts)| ts.iter().any(|t| inside(t, x, z)))
                        .map(|(s, _)| s)
                        .collect();
                    if !covering.is_empty() {
                        any += 1;
                    }
                    for (i, a) in covering.iter().enumerate() {
                        for b in &covering[i + 1..] {
                            *twice.entry((*a, *b)).or_default() += 1;
                        }
                    }
                    z += step;
                }
                x += step;
            }
            (any, twice)
        };
        let (any1, twice1) = count(&t1);
        let (any2, twice2) = count(&t2);
        let m2 = |n: usize| n as f32 * (step / 100.0) * (step / 100.0);
        for ((a, b), n) in &twice2 {
            println!(
                "  as authored: {} and {} both cover {:.0} m2",
                SHEETS[*a].poly,
                SHEETS[*b].poly,
                m2(*n)
            );
        }
        println!(
            "  covered {:.0} m2 -> {:.0} m2; covered twice {:.0} m2 -> {:.0} m2",
            m2(any2),
            m2(any1),
            twice2.values().map(|n| m2(*n)).sum::<f32>(),
            twice1.values().map(|n| m2(*n)).sum::<f32>()
        );
        assert_eq!(any1, any2, "no hole");
        assert!(twice1.is_empty(), "{twice1:?}");
        assert!(twice2.values().sum::<usize>() > 1_000);
    }
}

/// **Nothing else moves** (the corpus): over all 108 mission scenes the
/// default world and the world with W12's two changes undone are the same
/// face for face, support polygon for support polygon, collider for
/// collider, path for path and origin for origin, but `buz1scn1`, the one
/// scene whose closure places `buz1are1` and the only one either change
/// touches.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn nothing_but_buz1_moves() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let mut placing = Vec::new();
    let mut touched = Vec::new();
    for name in &scenes {
        let closure = assembly::closure_of(&resources, name);
        if closure
            .iter()
            .any(|(resource, _)| resource.eq_ignore_ascii_case("buz1are1"))
        {
            placing.push(name.clone());
        }
        let a = world::assemble_with(&bytes, &closure, AssembleOptions::default());
        let b = world::assemble_with(&bytes, &closure, tall());
        let same = a.faces == b.faces
            && a.scenery_polygons == b.scenery_polygons
            && a.scenery == b.scenery
            && a.placement_origins == b.placement_origins
            && a.path_tasks
                .iter()
                .zip(&b.path_tasks)
                .all(|(p, q)| p.points == q.points)
            && a.buz1_mesa == mercs_app::buz1_mesa::Applied::default();
        if !same {
            touched.push(name.clone());
            println!(
                "{name}: {} faces against {}, {} placements and {} paths lowered, {} faces cut",
                a.faces.len(),
                b.faces.len(),
                a.buz1_mesa.moved.len(),
                a.buz1_mesa.paths.len(),
                a.buz1_mesa.clipped
            );
        }
    }
    println!("scenes placing buz1are1: {placing:?}; touched: {touched:?}");
    assert_eq!(placing, ["buz1scn1"]);
    assert_eq!(touched, ["buz1scn1"]);
}

/// A scene's mask inputs over its default world, as `relief-preview` reads
/// them (`relief_cliffs`).
fn relief_of(bytes: &[u8], scene: &str, options: AssembleOptions) -> (Relief, MaskInputs) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (runtime, _) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .expect("the scene should assemble");
    let scene_world = world::assemble_with(bytes, &closure, options);
    let inputs = mercs_app::relief_masks::mask_inputs(&scene_world, &runtime).inputs;
    let names = closure.iter().map(|(name, _)| name.as_str());
    let (_, class) = mercs_terrain::world_floor(scene, names).expect("a floor");
    let relief = Relief::new(
        scene,
        &ReliefParams {
            class,
            scale: 20.0 * mercs_terrain::scene_strength(scene),
            recipe: Recipe::CURRENT,
            features: Features::DEFAULT,
            ..ReliefParams::default()
        },
        &inputs,
    );
    (relief, inputs)
}

/// **The class 2 craft fly where they flew over the top**: on the lowered
/// mesa as on the tall one, each holds its height (88 m over the top both
/// ways; 188 m over the plain, where it was 1,947 m), flies out over the
/// plain and strafes the player standing at the start, who dies; their
/// tracks, compared tick for tick, are printed with the first tick they
/// part by more than a metre. Under them and under the paths the plain's
/// relief (Enhanced's recipe at 20, round the lowered foot) stays at least
/// 50 m below.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn buz1s_craft_fly_where_they_flew() {
    let bytes = archive();
    let drop = DROP as f32;
    let mut low = mission(&bytes, "buz1scn1", AssembleOptions::default());
    let mut high = mission(&bytes, "buz1scn1", tall());
    let craft: Vec<usize> = (0..low.runtime.ai.len())
        .filter(|i| low.runtime.ai[*i].mech.spec.actor_class == 2)
        .collect();
    assert_eq!(craft.len(), 4);
    let (relief, _) = relief_of(&bytes, "buz1scn1", AssembleOptions::default());
    let mut parted: Option<u32> = None;
    let mut worst = 0.0f32;
    let mut clearance = f32::MAX;
    let (mut shots_low, mut shots_high) = (0usize, 0usize);
    let (mut dead_low, mut dead_high) = (None, None);
    for tick in 1..=20_000u32 {
        low.runtime.step(&MechInput::default());
        high.runtime.step(&MechInput::default());
        for &f in &craft {
            let (a, b) = (&high.runtime.ai[f].mech, &low.runtime.ai[f].mech);
            assert_eq!(b.position.y, 195_000.0 - drop - 268.0, "craft {f} held");
            assert_eq!(a.position.y, 195_000.0 - 268.0);
            let apart = (a.position.x - b.position.x)
                .hypot(a.position.z - b.position.z)
                .max((a.position.y - drop - b.position.y).abs());
            worst = worst.max(apart);
            if apart > 100.0 && parted.is_none() {
                parted = Some(tick);
            }
            if tick % 50 == 0 {
                let ground = relief.height(f64::from(b.position.x), f64::from(b.position.z)) as f32;
                clearance = clearance.min(b.position.y + b.spec.model_floor - ground.max(0.0));
            }
            shots_low += b.last_shots.len();
            shots_high += a.last_shots.len();
        }
        if dead_low.is_none() && low.runtime.pilots[0].mech.destroyed {
            dead_low = Some(tick);
        }
        if dead_high.is_none() && high.runtime.pilots[0].mech.destroyed {
            dead_high = Some(tick);
        }
    }
    println!(
        "craft tracks: first parted by a metre at tick {parted:?}, the most {:.1} m; shots {shots_high} -> {shots_low}; the player died at {dead_high:?} -> {dead_low:?}; the craft's lowest point over the relief {:.0} m",
        worst / 100.0,
        clearance / 100.0
    );
    assert!(
        dead_low.is_some() && dead_high.is_some(),
        "the strafing kills both ways"
    );
    assert!(clearance > 5_000.0, "{clearance}");
    // The paths over the relief.
    let mut lowest = f32::MAX;
    for task in &low.world.path_tasks {
        if !PATHS
            .iter()
            .any(|(r, _)| r.eq_ignore_ascii_case(&task.resource))
        {
            continue;
        }
        for p in &task.points {
            let ground = relief.height(f64::from(p.position[0]), f64::from(p.position[2])) as f32;
            lowest = lowest.min(p.position[1] - ground.max(0.0));
        }
    }
    println!(
        "the paths' points stand at least {:.0} m over the relief",
        lowest / 100.0
    );
    assert!(lowest > 5_000.0, "{lowest}");
}

/// The steepest triangle's slope, in degrees, of the 4 m cell at `(x, z)`.
fn cell_degrees(relief: &Relief, x: f64, z: f64) -> f64 {
    let step = 400.0;
    let h = |x: f64, z: f64| relief.height(x, z);
    let (a, b, c, d) = (
        h(x, z),
        h(x + step, z),
        h(x, z + step),
        h(x + step, z + step),
    );
    let one = ((b - a) / step).hypot((c - a) / step);
    let two = ((d - c) / step).hypot((d - b) / step);
    one.max(two).atan().to_degrees()
}

/// **R9's 35.06 degree cell after the lowering** (runtime (80000, -129600),
/// on the plain 337 m past the authored foot): its slope under Enhanced's
/// recipe at 20 over the tall mesa's masks and over the lowered mesa's, and
/// its distance to the nearest foot vertex of each. The measurement the
/// brief's step 3 asks for; R9's own test (`relief_cliffs::`) holds the
/// window's steepest.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn r9s_cell_after_the_lowering() {
    let bytes = archive();
    let (x, z) = (80_000.0, -129_600.0);
    let mut slopes = Vec::new();
    for options in [tall(), AssembleOptions::default()] {
        let (relief, inputs) = relief_of(&bytes, "buz1scn1", options);
        let foot = inputs
            .sheets
            .iter()
            .flatten()
            .map(|p| (p[0] - x).hypot(p[1] - z))
            .fold(f64::MAX, f64::min);
        let degrees = cell_degrees(&relief, x, z);
        println!(
            "{:?}: R9's cell {degrees:.2} degrees, {:.0} m from the nearest sheet corner",
            options.buz1_mesa,
            foot / 100.0
        );
        slopes.push(degrees);
    }
    assert!(
        slopes[0] > 35.0,
        "the authored mesa's cell: {:.2}",
        slopes[0]
    );
    assert!(slopes[1] < slopes[0], "{slopes:?}");
}

/// One drawn face of the mesa's five sheets: its sheet, its corners and its
/// unit normal (the face's own, as the cull takes it).
struct SheetFace {
    key: i16,
    corners: Vec<[f64; 3]>,
    normal: [f64; 3],
}

/// The five sheets' drawn faces.
fn sheet_faces(world: &MissionWorld) -> Vec<SheetFace> {
    let mut out = Vec::new();
    for sheet in &SHEETS {
        let range = world.placement_faces[&(RESOURCE.to_owned(), sheet.key)].clone();
        for face in &world.faces[range] {
            let Some(n) = face.normal() else {
                continue;
            };
            let n = [f64::from(n.x), f64::from(n.y), f64::from(n.z)];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length <= 0.0 {
                continue;
            }
            out.push(SheetFace {
                key: sheet.key,
                corners: face.positions[..face.corners]
                    .iter()
                    .map(|c| [f64::from(c.x), f64::from(c.y), f64::from(c.z)])
                    .collect(),
                normal: [n[0] / length, n[1] / length, n[2] / length],
            });
        }
    }
    out
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Whether `p` lies in `face`'s plane (within 2 units) and inside its
/// outline or within 2 units of it, seen along its normal's largest axis.
fn on_face(face: &SheetFace, p: [f64; 3]) -> bool {
    if dot(sub(p, face.corners[0]), face.normal).abs() > 2.0 {
        return false;
    }
    let drop = (0..3)
        .max_by(|&a, &b| face.normal[a].abs().total_cmp(&face.normal[b].abs()))
        .unwrap_or(1);
    let keep: Vec<usize> = (0..3).filter(|&a| a != drop).collect();
    let n = face.corners.len();
    let mut sign = 0.0f64;
    for i in 0..n {
        let (u, v) = (face.corners[i], face.corners[(i + 1) % n]);
        let c = (v[keep[0]] - u[keep[0]]) * (p[keep[1]] - u[keep[1]])
            - (v[keep[1]] - u[keep[1]]) * (p[keep[0]] - u[keep[0]]);
        let edge = (v[keep[0]] - u[keep[0]]).hypot(v[keep[1]] - u[keep[1]]);
        if c.abs() <= 2.0 * edge {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

/// **The five sheets' open edges off the floor**: every edge of their drawn
/// faces, the corners merged within 2.5 units across the sheets (their seam
/// copies lie within 1.01 units of each other) and an edge split wherever
/// another corner lies on it, that one face alone uses, less those lying in
/// another face's plane inside its outline (the sheets overlap on the top)
/// and those on the floor (the foot). Each as its sheet and its two ends.
fn open_edges(faces: &[SheetFace]) -> Vec<(i16, [f64; 3], [f64; 3])> {
    const TOL: f64 = 2.5;
    let mut nodes: Vec<[f64; 3]> = Vec::new();
    let mut ids: Vec<Vec<usize>> = Vec::new();
    for face in faces {
        let mut list = Vec::new();
        for &p in &face.corners {
            let found = nodes
                .iter()
                .position(|q| dot(sub(*q, p), sub(*q, p)) <= TOL * TOL);
            list.push(found.unwrap_or_else(|| {
                nodes.push(p);
                nodes.len() - 1
            }));
        }
        ids.push(list);
    }
    let mut uses: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (index, list) in ids.iter().enumerate() {
        for k in 0..list.len() {
            let (a, b) = (list[k], list[(k + 1) % list.len()]);
            if a == b {
                continue;
            }
            let (pa, pb) = (nodes[a], nodes[b]);
            let d = sub(pb, pa);
            let length = dot(d, d).sqrt();
            let unit = [d[0] / length, d[1] / length, d[2] / length];
            let mut on: Vec<(f64, usize)> = (0..nodes.len())
                .filter(|&c| c != a && c != b)
                .filter_map(|c| {
                    let q = sub(nodes[c], pa);
                    let t = dot(q, unit);
                    let off = sub(q, [unit[0] * t, unit[1] * t, unit[2] * t]);
                    (t > TOL && t < length - TOL && dot(off, off) <= TOL * TOL).then_some((t, c))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            let chain: Vec<usize> = std::iter::once(a)
                .chain(on.iter().map(|o| o.1))
                .chain(std::iter::once(b))
                .collect();
            for pair in chain.windows(2) {
                uses.entry((pair[0].min(pair[1]), pair[0].max(pair[1])))
                    .or_default()
                    .push(index);
            }
        }
    }
    let mut open = Vec::new();
    for ((a, b), users) in &uses {
        if users.len() != 1 {
            continue;
        }
        let (pa, pb) = (nodes[*a], nodes[*b]);
        if pa[1].abs() < 1.0 && pb[1].abs() < 1.0 {
            continue;
        }
        let middle = [
            (pa[0] + pb[0]) / 2.0,
            (pa[1] + pb[1]) / 2.0,
            (pa[2] + pb[2]) / 2.0,
        ];
        let covered = faces.iter().enumerate().any(|(index, face)| {
            index != users[0] && on_face(face, middle) && on_face(face, pa) && on_face(face, pb)
        });
        if !covered {
            open.push((faces[users[0]].key, pa, pb));
        }
    }
    open.sort_by(|x, y| x.1[0].total_cmp(&y.1[0]));
    open
}

/// Twice the signed area of a polygon in `(x, z)`.
fn area2(p: &[[f64; 2]]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum()
}

/// A face's outline in `(x, z)`, counter-clockwise.
fn plan(face: &SheetFace) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = face.corners.iter().map(|c| [c[0], c[2]]).collect();
    if area2(&p) < 0.0 {
        p.reverse();
    }
    p
}

/// The area two convex counter-clockwise outlines share, square metres.
fn shared_m2(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    let mut rest = a.to_vec();
    for i in 0..b.len() {
        if rest.len() < 3 {
            return 0.0;
        }
        let (p, q) = (b[i], b[(i + 1) % b.len()]);
        let side = |r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let mut out = Vec::new();
        for j in 0..rest.len() {
            let (u, v) = (rest[j], rest[(j + 1) % rest.len()]);
            let (su, sv) = (side(u), side(v));
            if su >= 0.0 {
                out.push(u);
            }
            if (su >= 0.0) != (sv >= 0.0) {
                let t = su / (su - sv);
                out.push([u[0] + t * (v[0] - u[0]), u[1] + t * (v[1] - u[1])]);
            }
        }
        rest = out;
    }
    if rest.len() < 3 {
        0.0
    } else {
        area2(&rest).abs() / 2.0 / 10_000.0
    }
}

/// **What lies over the pits**: the area each flat face at the top's height
/// (facing up or down) shares in plan with the pits' faces (the sheets'
/// upward faces at or under the top reaching half a metre under it), and
/// the area two sheets' upward flat faces at the top share (W12's), square
/// metres.
fn over_the_pits(faces: &[SheetFace], top: f64) -> (f64, f64) {
    let flat: Vec<&SheetFace> = faces
        .iter()
        .filter(|f| f.corners.iter().all(|c| (c[1] - top).abs() <= 0.5))
        .collect();
    let pits: Vec<Vec<[f64; 2]>> = faces
        .iter()
        .filter(|f| {
            f.normal[1] > 0.05
                && f.corners
                    .iter()
                    .all(|c| c[1] <= top + 0.5 && c[1] >= top - 1_000.0)
                && f.corners.iter().any(|c| c[1] < top - 50.0)
        })
        .map(plan)
        .collect();
    let mut over = 0.0;
    for f in &flat {
        let p = plan(f);
        over += pits.iter().map(|q| shared_m2(&p, q)).sum::<f64>();
    }
    let mut twice = 0.0;
    for (i, a) in flat.iter().enumerate() {
        for b in &flat[i + 1..] {
            if a.key != b.key && a.normal[1] > 0.0 && b.normal[1] > 0.0 {
                twice += shared_m2(&plan(a), &plan(b));
            }
        }
    }
    (over, twice)
}

/// The highest face covering `(x, z)`: the top region's upward faces (every
/// corner within 15 m under the top), or (`walls`) any face of the five
/// sheets, as the support takes them: `TL1CRCLA`'s wall leans over a pit's
/// floor at its south-eastern notch by a few metres, facing down, in W12's
/// world as in the mended one.
fn drawn_height(faces: &[SheetFace], top: f64, walls: bool, x: f64, z: f64) -> Option<f64> {
    faces
        .iter()
        .filter(|f| {
            f.normal[1].abs() > 1e-3
                && (walls
                    || (f.normal[1] > 0.05 && f.corners.iter().all(|c| c[1] >= top - 1_500.0)))
        })
        .filter_map(|f| {
            let c = &f.corners;
            (1..c.len() - 1).find_map(|k| {
                let t = [
                    [c[0][0] as f32, c[0][1] as f32, c[0][2] as f32],
                    [c[k][0] as f32, c[k][1] as f32, c[k][2] as f32],
                    [c[k + 1][0] as f32, c[k + 1][1] as f32, c[k + 1][2] as f32],
                ];
                inside(&t, x as f32, z as f32).then(|| {
                    let n = f.normal;
                    c[0][1] - (n[0] * (x - c[0][0]) + n[2] * (z - c[0][2])) / n[1]
                })
            })
        })
        .reduce(f64::max)
}

/// **W14: buz1's western wall closed, its pits one surface, its runway 3 cm
/// over the top** (the owner's Q9 of stage 7; `Mesa::Mended`, the default,
/// against W12's `Mesa::Lowered`):
/// - **the walls**: the five sheets' open edges off the floor reaching under
///   the top go from W12's (the `TL1CRCLB`/`C` seam split from the foot to
///   the rim on the western wall, and the 16-bit archive's five pit
///   notches) to none, and every wall face stays a cliff;
/// - **the pits**: no flat face at the top's height lies over a pit's face
///   (W12's world has thousands of square metres), no two sheets' upward
///   faces coincide (W12's correction kept), the top covered where it was
///   (a grid every 2 m), and the support at every grid point over a pit
///   the pit that is drawn (W12's held a Mech on the plane over it);
/// - **the runway**: its strips' faces 3 cm over the top and its lines 3 cm
///   over the strips (92 cm and 1.24 m as authored), the support on them
///   likewise;
/// - **nothing else**: every other placement's faces and origin, the paths,
///   the markers and the actors as W12's.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
#[allow(clippy::too_many_lines)]
fn buz1s_west_wall_closes_its_pits_clean_and_its_runway_settles() {
    let bytes = archive();
    let mended = mission(&bytes, "buz1scn1", AssembleOptions::default());
    let before = mission(&bytes, "buz1scn1", w12());
    let top = f64::from(LOWERED_TOP);
    let applied = &mended.world.buz1_mesa;
    assert!(applied.lowered && applied.mended && !before.world.buz1_mesa.mended);
    println!(
        "mended: {} notch corners, {} faces and {} collision triangles cut into {} pieces, {:.1} m2 of flat top no longer over a pit",
        applied.notches,
        applied.pit_faces,
        applied.pit_triangles,
        applied.pit_pieces,
        applied.pit_m2
    );
    let (faces_m, faces_b) = (sheet_faces(&mended.world), sheet_faces(&before.world));

    // The walls.
    let (open_b, open_m) = (open_edges(&faces_b), open_edges(&faces_m));
    let name = |key: i16| SHEETS.iter().find(|s| s.key == key).map_or("?", |s| s.poly);
    for (key, a, b) in &open_b {
        println!(
            "  W12's open edge on {}: ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0})",
            name(*key),
            a[0],
            a[1],
            a[2],
            b[0],
            b[1],
            b[2]
        );
    }
    println!(
        "open edges off the floor: W12's {} -> {}",
        open_b.len(),
        open_m.len()
    );
    // The control: the seam split on the western wall (+x, the HUD's west)
    // from the foot, and the notches.
    assert!(
        open_b
            .iter()
            .any(|(key, a, b)| *key == 23 && a[0] > 25_000.0 && a[1].min(b[1]) < 3_000.0),
        "W12's seam split on the western wall"
    );
    assert!(open_b.len() >= 40, "{}", open_b.len());
    // Every edge with an end under the top's height (the walls, the
    // notches) closed. An open edge lying flat at the top's height is a cut
    // piece's edge along the outline of a face that covers the other side
    // (the grid below finds no hole); one of them, along `TL1CRCLD`'s edge
    // near the western rim, holds the archive's own wedge, 2.5 cm at its
    // widest over 17 m, in the tall mesa as in W12's.
    let flat = |a: &[f64; 3], b: &[f64; 3]| (a[1] - top).abs() < 0.5 && (b[1] - top).abs() < 0.5;
    let walls_m: Vec<_> = open_m.iter().filter(|(_, a, b)| !flat(a, b)).collect();
    println!(
        "  of them flat at the top: W12's {}, mended {}",
        open_b.iter().filter(|(_, a, b)| flat(a, b)).count(),
        open_m.len() - walls_m.len()
    );
    assert!(walls_m.is_empty(), "{walls_m:?}");
    let (slopes_m, slopes_b): (Vec<f32>, Vec<f32>) = SHEETS
        .iter()
        .map(|s| {
            (
                wall_slopes(&mended.world, s.key, LOWERED_TOP as f32),
                wall_slopes(&before.world, s.key, LOWERED_TOP as f32),
            )
        })
        .fold((Vec::new(), Vec::new()), |(mut m, mut b), (x, y)| {
            m.extend(x);
            b.extend(y);
            (m, b)
        });
    assert_eq!(slopes_m.len(), slopes_b.len(), "the same wall faces");
    let steepest_change = slopes_m
        .iter()
        .zip(&slopes_b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    let least = slopes_m.iter().copied().fold(f32::MAX, f32::min);
    println!(
        "wall faces: the least slope {least:.1} degrees, the most one moved from W12's {steepest_change:.1}"
    );
    assert!(least >= 60.0, "{least}");
    assert!(steepest_change <= 21.0, "{steepest_change}");

    // The pits.
    let (over_b, twice_b) = over_the_pits(&faces_b, top);
    let (over_m, twice_m) = over_the_pits(&faces_m, top);
    println!(
        "flat top over the pits: W12's {over_b:.1} m2 -> {over_m:.2} m2; two sheets' top faces coinciding {twice_b:.2} -> {twice_m:.2} m2"
    );
    assert!(over_b > 5_000.0, "the control: {over_b}");
    assert!(over_m < 1.0, "{over_m}");
    assert!(twice_b < 1.0 && twice_m < 1.0);
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for f in faces_b
        .iter()
        .filter(|f| f.corners.iter().all(|c| c[1] >= top - 1_500.0))
    {
        for c in &f.corners {
            lo = [lo[0].min(c[0]), lo[1].min(c[2])];
            hi = [hi[0].max(c[0]), hi[1].max(c[2])];
        }
    }
    let step = 200.0;
    let (mut covered_b, mut covered_m, mut lost, mut pit_points, mut held_b, mut stood_m) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut astray = Vec::new();
    let mut x = lo[0] + step / 2.0;
    while x < hi[0] {
        let mut z = lo[1] + step / 2.0;
        while z < hi[1] {
            let (hb, hm) = (
                drawn_height(&faces_b, top, false, x, z),
                drawn_height(&faces_m, top, false, x, z),
            );
            covered_b += usize::from(hb.is_some());
            covered_m += usize::from(hm.is_some());
            lost += usize::from(hb.is_some() && hm.is_none());
            if let Some(h) = hm
                && h < top - 50.0
            {
                pit_points += 1;
                let (sb, sm) = (
                    before
                        .world
                        .support
                        .height_at(x as f32, z as f32, top as f32),
                    mended
                        .world
                        .support
                        .height_at(x as f32, z as f32, top as f32),
                );
                held_b += usize::from((f64::from(sb) - top).abs() < 1.0);
                let seen = drawn_height(&faces_m, top, true, x, z).unwrap_or(h);
                if (f64::from(sm) - h).abs() < 1.0 || (f64::from(sm) - seen).abs() < 1.0 {
                    stood_m += 1;
                } else if astray.len() < 8 {
                    astray.push((x, z, h, sm));
                }
            }
            z += step;
        }
        x += step;
    }
    let m2 = |n: usize| n as f64 * 4.0;
    println!(
        "the top covered {:.0} m2 -> {:.0} m2; over the pits {:.0} m2, where W12's support held {:.0} m2 at the top's height and the mended stands on the pit drawn over {:.0} m2",
        m2(covered_b),
        m2(covered_m),
        m2(pit_points),
        m2(held_b),
        m2(stood_m)
    );
    println!(
        "  covered by W12's top and not the mended: {lost} points; the support away from the drawn pit at {astray:?}"
    );
    assert_eq!(lost, 0, "no hole");
    assert!(held_b > 1_000, "the control: {held_b}");
    assert_eq!(stood_m, pit_points, "the support is the pit drawn");

    // The runway.
    for (key, height_m, height_b) in [
        (2, 10_003.0, 10_092.0),
        (3, 10_003.0, 10_092.0),
        (4, 10_003.0, 10_092.0),
        (6, 10_006.0, 10_124.0),
        (7, 10_006.0, 10_124.0),
    ] {
        let (cm, cb) = (
            corners(&mended.world, RESOURCE, key),
            corners(&before.world, RESOURCE, key),
        );
        assert!(!cm.is_empty() && cm.len() == cb.len(), "#{key}");
        assert!(cm.iter().all(|c| c[1] == height_m), "#{key}: {cm:?}");
        assert!(cb.iter().all(|c| c[1] == height_b), "#{key}");
        for (a, b) in cm.iter().zip(&cb) {
            assert_eq!((a[0], a[2]), (b[0], b[2]), "#{key} only comes down");
        }
    }
    let strip = corners(&mended.world, RESOURCE, 2);
    let (sx, sz) = (
        strip.iter().map(|c| c[0]).sum::<f32>() / strip.len() as f32,
        strip.iter().map(|c| c[2]).sum::<f32>() / strip.len() as f32,
    );
    let (on_m, on_b) = (
        mended.world.support.height_at(sx, sz, LOWERED_TOP as f32),
        before.world.support.height_at(sx, sz, LOWERED_TOP as f32),
    );
    println!("the support on TL1STRPR at ({sx:.0}, {sz:.0}): {on_b} -> {on_m}");
    assert!(on_m == 10_003.0 || on_m == 10_006.0, "{on_m}");
    assert!(on_b == 10_092.0 || on_b == 10_124.0, "{on_b}");

    // Nothing else.
    let mended_keys: Vec<i16> = SHEETS
        .iter()
        .map(|s| s.key)
        .chain(mercs_app::buz1_mesa::RUNWAY.iter().map(|r| r.0))
        .collect();
    for (pair, range) in &before.world.placement_faces {
        if pair.0 == RESOURCE && mended_keys.contains(&pair.1) {
            continue;
        }
        let other = &mended.world.placement_faces[pair];
        assert_eq!(
            before.world.faces[range.clone()],
            mended.world.faces[other.clone()],
            "{pair:?}"
        );
    }
    for (pair, a) in &before.world.placement_origins {
        let b = mended.world.placement_origins[pair];
        let sink = mercs_app::buz1_mesa::RUNWAY
            .iter()
            .find(|r| pair.0 == RESOURCE && r.0 == pair.1)
            .map_or(0.0, |r| r.1 as f32);
        assert_eq!([b[0], b[1] + sink, b[2]], *a, "{pair:?}");
    }
    for (a, b) in before.world.path_tasks.iter().zip(&mended.world.path_tasks) {
        assert_eq!(a.points, b.points, "{}", a.resource);
    }
    assert_eq!(
        before.runtime.world.markers.len(),
        mended.runtime.world.markers.len()
    );
    for slot in 0..before.runtime.world.markers.len() as i32 {
        assert_eq!(
            before.runtime.world.markers.get(slot).map(|m| m.position),
            mended.runtime.world.markers.get(slot).map(|m| m.position)
        );
    }
    assert_eq!(
        before.runtime.pilots[0].mech.position,
        mended.runtime.pilots[0].mech.position
    );
    for (a, b) in before.runtime.ai.iter().zip(&mended.runtime.ai) {
        assert_eq!(a.mech.position, b.mech.position);
    }
    for (s, h) in before.statics.iter().zip(&mended.statics) {
        assert_eq!(
            before.runtime.world.position(s.handle),
            mended.runtime.world.position(h.handle),
            "{}",
            s.name
        );
    }
}
