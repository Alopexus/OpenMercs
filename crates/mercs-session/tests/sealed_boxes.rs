//! **The campaign's boxed pieces whose drawn shells are sealed** (`RULE` 120,
//! ADR 0242; the owner, of the pieces whose boxes hold floor a Mech is
//! stopped on with nothing drawn: "Alright, we'll set that up as a task for
//! later", and "Yes" to it on checklist 3).
//!
//! Both original builds box a kind-0 or kind-1 node by its vertices' world
//! box. `RULE` 113 gave a slender closed piece its drawn triangles; this rule
//! gives them to a piece whose shells are sealed (`mercs_app::sealed_boxes`)
//! and whose box holds a wide floor with nothing drawn over it. Here: what the
//! drawn form meets on a DropShip's open mesh (the finding the rule is built
//! on), and the census of every kind-0 and kind-1 box collider in the 108
//! scenes and the 13 MercNet maps, its selection asserted piece by piece.
//!
//! Archive tests: `MERCS_PRJ` names the archive. `SEALED_BOXES_DUMP=<dir>`
//! writes the census's table (`sealed.tsv`).
//!
//! ```text
//! cargo test --release -p mercs-session --test sealed_boxes -- --ignored --nocapture
//! ```

use std::collections::HashMap;
use std::fmt::Write as _;

use mercs_app::sealed_boxes::{self, SealedBoxes};
use mercs_app::slender_boxes;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::rules::FlightRules;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{PolygonRange, Target, segment_hit};

/// A scene's closure: each resource's name and bytes.
type Closure = Vec<(String, Vec<u8>)>;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The scene's world as a flight under `ruleset` assembles it, its sealed
/// boxes measured as `sealed` says, at `RULE` 120's own floor and with
/// `RULE` 123's open pieces boxed (`RULE` 122 lowered the floor and `RULE`
/// 123 draws pieces this census counts as boxes: each would move the
/// census of `RULE` 120, which `sealed_floor` and `open_boxes` census).
fn world(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
    ruleset: Ruleset,
    sealed: SealedBoxes,
) -> MissionWorld {
    let rules = FlightRules::of(ruleset);
    let options = mercs_app::world_repairs::AssembleOptions {
        sealed_boxes: sealed,
        sealed_floor: mercs_app::sealed_boxes::SealedFloor::Wide,
        open_boxes: mercs_app::open_boxes::OpenBoxes::Boxed,
        ..mercs_session::world_repair::options(&rules)
    };
    mercs_app::world::assemble_with(bytes, closure, options)
}

/// Each placement's `POLY` name and node kind, by its resource (upper-cased)
/// and its authored instance key.
fn placements(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
) -> HashMap<(String, i16), (String, i16)> {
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
                (name, placement.node_kind),
            );
        }
    }
    out
}

/// A placement's drawn faces as triangles (each face fanned from its first
/// corner).
fn drawn(world: &MissionWorld, pair: &(String, i16)) -> Vec<[Vector3; 3]> {
    let Some(range) = world.placement_faces.get(pair) else {
        return Vec::new();
    };
    let v = |p: &mercs_render::math::Vec3| Vector3 {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let mut out = Vec::new();
    for face in &world.faces[range.clone()] {
        let corners = &face.positions[..face.corners];
        for i in 1..corners.len().saturating_sub(1) {
            out.push([v(&corners[0]), v(&corners[i]), v(&corners[i + 1])]);
        }
    }
    out
}

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

/// `target` with `polygons` as its collider (the array a hit indexes).
fn with_polygons(target: Target, polygons: &[[Vector3; 3]]) -> Target {
    Target {
        polygons: Some(PolygonRange {
            start: 0,
            count: polygons.len() as u32,
        }),
        ..target
    }
}

/// The highest upward face over `(x, z)` among `faces` (the support's
/// question from above), if any.
fn top_over(faces: &[[Vector3; 3]], x: f32, z: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in slender_boxes::upward(faces) {
        let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if area.abs() < f32::EPSILON {
            continue;
        }
        let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
        let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
        let w = 1.0 - u - v;
        if u < 0.0 || v < 0.0 || w < 0.0 {
            continue;
        }
        let y = u * a.y + v * b.y + w * c.y;
        best = Some(best.map_or(y, |b| b.max(y)));
    }
    best
}

/// The xz box of a shell's corners.
fn plan_box(triangles: &[[Vector3; 3]], shell: &sealed_boxes::Shell) -> (Vector3, Vector3) {
    let mut lo = point(f32::MAX, f32::MAX, f32::MAX);
    let mut hi = point(f32::MIN, f32::MIN, f32::MIN);
    for &t in &shell.triangles {
        for c in triangles[t] {
            lo = point(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z));
            hi = point(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z));
        }
    }
    (lo, hi)
}

/// **What the drawn form meets on a DropShip's open mesh** (step one of
/// the rule's lane: the finding it is built on). `tra1scn1`'s `V_BDROPC`:
/// what `RULE` 113's measure says of it; its shells, their loops and their
/// winding as drawn; and what a shot meets against its triangles as drawn
/// and as each shell is wound out, and against its box: under the dome
/// between the legs, at a leg from outside and from inside, at the dome from
/// above and from below; and what the support takes from above.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_drawn_form_meets_at_a_dropship() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let closure = mercs_assets::mission_runtime::closure_of(&resources, "tra1scn1");
    let boxed = world(&bytes, &closure, Ruleset::ENHANCED, SealedBoxes::Boxed);
    let names = placements(&bytes, &closure);
    let (index, pair) = boxed
        .scenery_keys
        .iter()
        .enumerate()
        .find(|(_, key)| names.get(*key).is_some_and(|(poly, _)| poly == "V_BDROPC"))
        .map(|(i, key)| (i, key.clone()))
        .expect("tra1scn1 has a DropShip");
    let target = boxed.scenery[index];
    assert!(target.polygons.is_none(), "boxed today");
    let triangles = drawn(&boxed, &pair);
    println!(
        "{}:{} V_BDROPC, {} triangles, box {:.2}..{:.2} x {:.2}..{:.2} y {:.2}..{:.2} z (m)",
        pair.0,
        pair.1,
        triangles.len(),
        target.min.x / 100.0,
        target.max.x / 100.0,
        target.min.y / 100.0,
        target.max.y / 100.0,
        target.min.z / 100.0,
        target.max.z / 100.0
    );
    // What RULE 113's measure and predicate say of it.
    let shape = slender_boxes::measure(&triangles).expect("drawn");
    println!(
        "RULE 113: closed {}, enclosed {:.0} m3, hull share {:.3}, selects {}",
        shape.closed,
        shape.enclosed_volume / 1e6,
        shape.hull_share(),
        slender_boxes::selects(&shape)
    );
    assert!(!shape.closed && shape.enclosed_volume == 0.0);
    assert!(
        !slender_boxes::selects(&shape),
        "an open mesh: never RULE 113's"
    );
    // Its shells as drawn.
    let seal = sealed_boxes::seal_measured(&triangles).expect("drawn");
    let mut dome = 0;
    for (s, shell) in seal.shells.iter().enumerate() {
        let (lo, hi) = plan_box(&triangles, shell);
        println!(
            "  shell {s}: {} triangles, consistent {}, loops at the floor {}, buried {}, exposed {}, capped volume {:.0} m3 ({}), sealed {}, x {:.2}..{:.2} y {:.2}..{:.2} z {:.2}..{:.2} m",
            shell.triangles.len(),
            shell.consistent,
            shell.floor_loops,
            shell.buried_loops,
            shell.exposed_loops,
            shell.volume / 1e6,
            if shell.volume > 0.0 {
                "wound out"
            } else {
                "wound in"
            },
            shell.sealed,
            lo.x / 100.0,
            hi.x / 100.0,
            lo.y / 100.0,
            hi.y / 100.0,
            lo.z / 100.0,
            hi.z / 100.0
        );
        if shell.triangles.len() > seal.shells[dome].triangles.len() {
            dome = s;
        }
    }
    println!(
        "sealed {}, free floor {:.0} m2 of the box's {:.0} m2",
        seal.sealed,
        seal.free_floor,
        f64::from(target.max.x - target.min.x) * f64::from(target.max.z - target.min.z) / 1e4
    );
    let legs: Vec<(Vector3, Vector3)> = seal
        .shells
        .iter()
        .enumerate()
        .filter(|(s, _)| *s != dome)
        .map(|(_, shell)| plan_box(&triangles, shell))
        .collect();
    let (dome_lo, dome_hi) = plan_box(&triangles, &seal.shells[dome]);
    // The dome's underside over each leg's top: how far the leg's open top
    // stands under (or in) the dome.
    let as_drawn: Vec<[Vector3; 3]> = seal.shells[dome]
        .triangles
        .iter()
        .map(|&t| triangles[t])
        .collect();
    for (lo, hi) in &legs {
        let (cx, cz) = ((lo.x + hi.x) / 2.0, (lo.z + hi.z) / 2.0);
        let down = segment_hit(
            point(cx, hi.y - 100.0, cz),
            point(cx, dome_hi.y + 100.0, cz),
            &with_polygons(
                target,
                &sealed_boxes::collider(&as_drawn, &seal_of(&as_drawn)),
            ),
            &sealed_boxes::collider(&as_drawn, &seal_of(&as_drawn)),
        );
        println!(
            "  leg x {:.2}..{:.2} z {:.2}..{:.2}: top {:.3} m; the dome's underside over its centre {}",
            lo.x / 100.0,
            hi.x / 100.0,
            lo.z / 100.0,
            hi.z / 100.0,
            hi.y / 100.0,
            down.map_or_else(
                || "none".to_owned(),
                |h| format!("{:.3} m", (hi.y - 100.0 + h.distance) / 100.0)
            )
        );
    }
    let floor = target.min.y;
    // A line across the box under the dome that no leg comes within 2 m of.
    let clear_z = {
        let mut best = (f32::MIN, target.min.z);
        let mut z = target.min.z + 100.0;
        while z < target.max.z - 100.0 {
            let gap = legs
                .iter()
                .map(|(lo, hi)| (lo.z - z).max(z - hi.z))
                .fold(f32::MAX, f32::min);
            // Nearest the middle among the clear lines.
            let middle = -(z - (target.min.z + target.max.z) / 2.0).abs();
            if gap > 200.0 && middle > best.0 {
                best = (middle, z);
            }
            z += 50.0;
        }
        best.1
    };
    let collider = sealed_boxes::collider(&triangles, &seal);
    let live: Vec<[Vector3; 3]> = seal
        .shells
        .iter()
        .flat_map(|s| s.triangles.iter().map(|&t| triangles[t]))
        .collect();
    let forms: [(&str, Option<&[[Vector3; 3]]>); 3] = [
        ("box", None),
        ("drawn as authored", Some(&live)),
        (
            "the collider (each shell wound out, its buried loops seated)",
            Some(&collider),
        ),
    ];
    let shoot = |from: Vector3, to: Vector3| -> Vec<String> {
        forms
            .iter()
            .map(|(name, faces)| {
                let hit = match faces {
                    None => segment_hit(from, to, &target, &[]),
                    Some(faces) => segment_hit(from, to, &with_polygons(target, faces), faces),
                };
                format!(
                    "{name}: {}",
                    hit.map_or_else(
                        || "passes".to_owned(),
                        |h| format!(
                            "stops at {:.2} m, normal ({:.2}, {:.2}, {:.2})",
                            h.distance / 100.0,
                            h.normal.x,
                            h.normal.y,
                            h.normal.z
                        )
                    )
                )
            })
            .collect()
    };
    let (west, east) = (target.min.x - 1_000.0, target.max.x + 1_000.0);
    let cases = [
        (
            "a shot 3 m up across the box under the dome, clear of the legs",
            point(west, floor + 300.0, clear_z),
            point(east, floor + 300.0, clear_z),
        ),
        (
            "a shot 3 m up at the first leg from outside the box",
            point(west, floor + 300.0, (legs[0].0.z + legs[0].1.z) / 2.0),
            point(
                (legs[0].0.x + legs[0].1.x) / 2.0,
                floor + 300.0,
                (legs[0].0.z + legs[0].1.z) / 2.0,
            ),
        ),
        (
            "a level segment 6.30 m up (the Cicada's sweep) at the first leg from outside the box",
            point(west, floor + 630.0, (legs[0].0.z + legs[0].1.z) / 2.0),
            point(
                (legs[0].0.x + legs[0].1.x) / 2.0,
                floor + 630.0,
                (legs[0].0.z + legs[0].1.z) / 2.0,
            ),
        ),
        (
            "a shot 3 m up from inside the first leg outward",
            point(
                (legs[0].0.x + legs[0].1.x) / 2.0,
                floor + 300.0,
                (legs[0].0.z + legs[0].1.z) / 2.0,
            ),
            point(east, floor + 300.0, (legs[0].0.z + legs[0].1.z) / 2.0),
        ),
        (
            "a shot down onto the dome's top at its centre",
            point(
                (dome_lo.x + dome_hi.x) / 2.0,
                target.max.y + 2_000.0,
                (dome_lo.z + dome_hi.z) / 2.0,
            ),
            point(
                (dome_lo.x + dome_hi.x) / 2.0,
                floor + 100.0,
                (dome_lo.z + dome_hi.z) / 2.0,
            ),
        ),
        (
            "a shot up into the dome's underside from 3 m over the floor, clear of the legs",
            point((target.min.x + target.max.x) / 2.0, floor + 300.0, clear_z),
            point(
                (target.min.x + target.max.x) / 2.0,
                target.max.y + 2_000.0,
                clear_z,
            ),
        ),
    ];
    for (what, from, to) in cases {
        println!("{what}:");
        for line in shoot(from, to) {
            println!("    {line}");
        }
    }
    let (cx, cz) = ((dome_lo.x + dome_hi.x) / 2.0, (dome_lo.z + dome_hi.z) / 2.0);
    println!(
        "the support from above at the dome's centre: box top {:.2} m; drawn as authored {:?}; wound out {:?} (m)",
        target.max.y / 100.0,
        top_over(&live, cx, cz).map(|y| y / 100.0),
        top_over(&collider, cx, cz).map(|y| y / 100.0)
    );
    // Each chassis's sweep height (`MGEO` field 0) against the slit between
    // a leg's open top and the dome's underside over it.
    let leg_top = legs.iter().map(|(_, hi)| hi.y).fold(f32::MIN, f32::max) - floor;
    let underside = dome_lo.y - floor;
    let mut chassis: Vec<String> = mercs_assets::mission_runtime::spawnable_mechs(&bytes)
        .into_iter()
        .map(|m| m.chassis)
        .collect();
    chassis.sort();
    chassis.dedup();
    for name in &chassis {
        if let Some(data) = mercs_assets::mission_runtime::chassis_actor_data(&bytes, name) {
            let sweep = data.vertical_extent;
            println!(
                "  chassis {name}: sweep {:.2} m over the feet, radius {:.2} m{}",
                sweep / 100.0,
                data.collision_radius / 100.0,
                if sweep > leg_top && sweep < underside {
                    "  <- in the slit over a leg"
                } else if sweep >= underside {
                    "  (meets the dome's underside where it is this low)"
                } else {
                    ""
                }
            );
        }
    }
    // The findings the rule stands on.
    let across = segment_hit(
        point(west, floor + 300.0, clear_z),
        point(east, floor + 300.0, clear_z),
        &with_polygons(target, &collider),
        &collider,
    );
    assert!(
        across.is_none(),
        "under the dome, between the legs, the drawn form is open"
    );
    assert!(
        segment_hit(
            point(west, floor + 300.0, clear_z),
            point(east, floor + 300.0, clear_z),
            &target,
            &[]
        )
        .is_some(),
        "the box stops it"
    );
    assert!(seal.sealed, "every shell sealed");
    println!("seated corners: {}", seal.seats.len());
    for (from, to) in seal.seats.iter().take(3) {
        println!(
            "  ({:.3}, {:.3}, {:.3}) m to ({:.3}, {:.3}, {:.3}) m",
            from.x / 100.0,
            from.y / 100.0,
            from.z / 100.0,
            to.x / 100.0,
            to.y / 100.0,
            to.z / 100.0
        );
    }
}

/// A shell's seal, alone.
fn seal_of(triangles: &[[Vector3; 3]]) -> sealed_boxes::Seal {
    sealed_boxes::seal_measured(triangles).expect("drawn")
}

/// One box collider, sealed and measured.
struct Piece {
    scene: String,
    pair: (String, i16),
    poly: String,
    moved: bool,
    turned: bool,
    slender: bool,
    seal: sealed_boxes::Seal,
    selected: bool,
}

/// **Every kind-0 and kind-1 box collider in the 108 scenes and the 13
/// MercNet maps, sealed and measured** (the census `RULE` 120's threshold
/// was placed by): its shells, their loops, whether it is sealed, and its
/// free floor; the pieces the threshold selects, its half and its quarter.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_campaigns_sealed_boxes() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let dump = std::env::var("SEALED_BOXES_DUMP").ok();
    let mut worlds: Vec<(String, Closure)> =
        mercs_assets::mission_runtime::mission_scenes(&resources)
            .into_iter()
            .map(|scene| {
                let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
                (scene, closure)
            })
            .collect();
    let missions = worlds.len();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    for map_path in mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path)) {
        let map = mercs_assets::mwm::MercNetMap::read(&map_path).expect("the map");
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        let closure = mercs_assets::mission_runtime::closure_of(&layered, &map.scene());
        worlds.push((map.scene(), closure));
    }
    println!(
        "{missions} mission scenes and {} MercNet maps",
        worlds.len() - missions
    );
    let mut pieces: Vec<Piece> = Vec::new();
    for (scene, closure) in &worlds {
        let closure = closure.as_slice();
        let boxed = world(&bytes, closure, Ruleset::ENHANCED, SealedBoxes::Boxed);
        let drawn_world = world(&bytes, closure, Ruleset::ENHANCED, SealedBoxes::Drawn);
        let classic = world(&bytes, closure, Ruleset::CLASSIC, SealedBoxes::Drawn);
        let keys = |w: &MissionWorld, list: &[usize]| -> Vec<(String, i16)> {
            list.iter().map(|&i| w.scenery_keys[i].clone()).collect()
        };
        assert_eq!(
            keys(&drawn_world, &drawn_world.sealed_boxes),
            keys(&classic, &classic.sealed_boxes),
            "{scene}: both presets select the same pieces"
        );
        assert!(boxed.sealed_boxes.is_empty(), "{scene}: boxed selects none");
        assert_eq!(
            keys(&boxed, &boxed.slender_boxes),
            keys(&drawn_world, &drawn_world.slender_boxes),
            "{scene}: RULE 113's selection is as it was"
        );
        let selected = keys(&drawn_world, &drawn_world.sealed_boxes);
        // Each selected piece's collider as drawn, for the plan pictures.
        if let Some(dir) = &dump {
            for &i in &drawn_world.sealed_boxes {
                let t = drawn_world.scenery[i];
                let Some(range) = t.polygons else { continue };
                let start = range.start as usize;
                let tris: Vec<[[f32; 3]; 3]> = drawn_world.scenery_polygons
                    [start..start + range.count as usize]
                    .iter()
                    .map(|tri| tri.map(|c| [c.x, c.y, c.z]))
                    .collect();
                let key = &drawn_world.scenery_keys[i];
                let json = serde_json::json!({
                    "scene": scene, "resource": key.0, "key": key.1,
                    "min": [t.min.x, t.min.y, t.min.z], "max": [t.max.x, t.max.y, t.max.z],
                    "tris": tris,
                });
                std::fs::write(
                    format!("{dir}/collider-{scene}-{}-{}.json", key.0, key.1),
                    json.to_string(),
                )
                .expect("a collider");
            }
        }
        let slender = keys(&boxed, &boxed.slender_boxes);
        let names = placements(&bytes, closure);
        for (i, target) in boxed.scenery.iter().enumerate() {
            let pair = &boxed.scenery_keys[i];
            let turned = boxed.turned_boxes.contains(&i);
            let is_slender = slender.contains(pair);
            if target.polygons.is_some() && !turned && !is_slender {
                continue;
            }
            let Some((poly, kind)) = names.get(pair).cloned() else {
                continue;
            };
            if !matches!(kind, 0 | 1) {
                continue;
            }
            let triangles = drawn(&boxed, pair);
            let Some(seal) = sealed_boxes::seal_measured(&triangles) else {
                continue;
            };
            let moved = boxed.path_tasks.iter().any(|task| {
                task.resource.eq_ignore_ascii_case(&pair.0) && task.subtree.contains(&pair.1)
            });
            pieces.push(Piece {
                scene: scene.clone(),
                pair: pair.clone(),
                poly,
                moved,
                turned,
                slender: is_slender,
                seal,
                selected: selected.contains(pair),
            });
        }
    }
    pieces.sort_by(|a, b| {
        b.seal
            .free_floor
            .total_cmp(&a.seal.free_floor)
            .then(a.scene.cmp(&b.scene))
            .then(a.pair.cmp(&b.pair))
    });
    let mut table = String::from(
        "scene\tresource\tkey\tpoly\tmoved\tturned\tslender\tsize_m\tshells\tconsistent\tfloor_loops\t\
         buried_loops\texposed_loops\tsealed\tfree_floor_m2\tfootprint_m2\tselected\n",
    );
    for p in &pieces {
        let s = &p.seal;
        let sum = |f: fn(&sealed_boxes::Shell) -> usize| s.shells.iter().map(f).sum::<usize>();
        let _ = writeln!(
            table,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}x{:.1}x{:.1}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{}",
            p.scene,
            p.pair.0,
            p.pair.1,
            p.poly,
            u8::from(p.moved),
            u8::from(p.turned),
            u8::from(p.slender),
            (s.max.x - s.min.x) / 100.0,
            (s.max.y - s.min.y) / 100.0,
            (s.max.z - s.min.z) / 100.0,
            s.shells.len(),
            u8::from(s.shells.iter().all(|sh| sh.consistent)),
            sum(|sh| sh.floor_loops),
            sum(|sh| sh.buried_loops),
            sum(|sh| sh.exposed_loops),
            u8::from(s.sealed),
            s.free_floor,
            f64::from(s.max.x - s.min.x) * f64::from(s.max.z - s.min.z) / 1e4,
            u8::from(p.selected),
        );
    }
    if let Some(dir) = &dump {
        std::fs::write(format!("{dir}/sealed.tsv"), &table).expect("the table");
    }
    let eligible = |p: &Piece| p.seal.sealed && !p.moved && !p.turned && !p.slender;
    let sealed_count = pieces.iter().filter(|p| p.seal.sealed).count();
    println!(
        "census: {} box colliders of kind 0 or 1; {} sealed ({} standing, unturned, not RULE 113's); {} with every shell consistent",
        pieces.len(),
        sealed_count,
        pieces.iter().filter(|p| eligible(p)).count(),
        pieces
            .iter()
            .filter(|p| p.seal.shells.iter().all(|s| s.consistent))
            .count()
    );
    let dropships: Vec<&Piece> = pieces
        .iter()
        .filter(|p| p.poly == "V_BDROPC" && !p.moved)
        .collect();
    for p in pieces.iter().filter(|p| p.poly == "V_BDROPC" && p.moved) {
        println!(
            "  a V_BDROPC a path task moves (keeps its world box): {} {}:{}",
            p.scene, p.pair.0, p.pair.1
        );
    }
    let least = dropships
        .iter()
        .map(|p| p.seal.free_floor)
        .fold(f64::MAX, f64::min);
    println!(
        "V_BDROPC standing: {} pieces, sealed {}, free floor {:.0} to {:.0} m2",
        dropships.len(),
        dropships.iter().filter(|p| p.seal.sealed).count(),
        least,
        dropships
            .iter()
            .map(|p| p.seal.free_floor)
            .fold(0.0, f64::max)
    );
    let threshold = sealed_boxes::SEALED_FLOOR;
    for (name, t) in [
        ("T", threshold),
        ("T/2", threshold / 2.0),
        ("T/4", threshold / 4.0),
    ] {
        let at: Vec<&Piece> = pieces
            .iter()
            .filter(|p| eligible(p) && p.seal.free_floor >= t)
            .collect();
        println!("{name} = {t:.0} m2 selects {} pieces:", at.len());
        for p in at {
            println!(
                "  {} {}:{} {} free floor {:.0} m2 of {:.0} m2, shells {}, selected {}",
                p.scene,
                p.pair.0,
                p.pair.1,
                p.poly,
                p.seal.free_floor,
                f64::from(p.seal.max.x - p.seal.min.x) * f64::from(p.seal.max.z - p.seal.min.z)
                    / 1e4,
                p.seal.shells.len(),
                p.selected
            );
        }
    }
    // The gap the threshold sits in: the least selected free floor and the
    // greatest left out, among the eligible.
    let lowest_in = pieces
        .iter()
        .filter(|p| eligible(p) && p.seal.free_floor >= threshold)
        .map(|p| p.seal.free_floor)
        .fold(f64::MAX, f64::min);
    let highest_out = pieces
        .iter()
        .filter(|p| eligible(p) && p.seal.free_floor < threshold)
        .map(|p| p.seal.free_floor)
        .fold(0.0, f64::max);
    println!(
        "the threshold {threshold:.0} m2 sits between the greatest left out, {highest_out:.0} m2, and the least selected, {lowest_in:.0} m2"
    );
    // Sealed pieces left out by being moved, turned or RULE 113's, with a
    // floor over the threshold.
    for p in pieces
        .iter()
        .filter(|p| p.seal.sealed && !eligible(p) && p.seal.free_floor >= threshold / 4.0)
    {
        println!(
            "  not this rule's ({}): {} {}:{} {} free floor {:.0} m2",
            if p.moved {
                "moved"
            } else if p.turned {
                "turned"
            } else {
                "RULE 113's"
            },
            p.scene,
            p.pair.0,
            p.pair.1,
            p.poly,
            p.seal.free_floor
        );
    }
    assert_eq!(dropships.len(), 8, "the eight standing DropShips");
    assert!(dropships.iter().all(|p| p.seal.sealed && p.selected));
    assert!(least >= threshold, "every DropShip selected");
    assert_eq!(
        threshold,
        (least / 1_000.0).floor() * 1_000.0,
        "the largest whole thousand that still selects all eight"
    );
    let mut chosen: Vec<String> = pieces
        .iter()
        .filter(|p| p.selected)
        .map(|p| format!("{}:{}:{}:{}", p.scene, p.pair.0, p.pair.1, p.poly))
        .collect();
    chosen.sort();
    println!("selected under RULE 120 ({}): {chosen:?}", chosen.len());
    let expected: Vec<String> = pieces
        .iter()
        .filter(|p| eligible(p) && p.seal.free_floor >= threshold)
        .map(|p| format!("{}:{}:{}:{}", p.scene, p.pair.0, p.pair.1, p.poly))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(chosen, expected, "the world selects what the census does");
    assert_eq!(chosen, EXPECTED, "the selection, piece by piece");
}

/// **RULE 120's selection, piece by piece** (scene, resource, key, `POLY`).
const EXPECTED: &[&str] = &[
    "gra3scn1:GRA3ARE2:1:V_BDROPC",
    "gra4scn1:GRA4ARE2:1:V_BDROPC",
    "gra5scn1:GRA5ARE2:1:V_BDROPC",
    "rec1scn1:REC1ARE3:1:S_1CRIER",
    "sig1scn1:SIG1ARE3:1:V_BDROPC",
    "sur1scn1:SUR1ARE2:1:S_1CRIER",
    "tra1scn1:TRA1ARE2:1:V_BDROPC",
    "tra2scn1:TRA2ARE2:1:V_BDROPC",
    "tra3scn1:TRA3ARE2:1:V_BDROPC",
    "tra4scn1:TRA4ARE2:1:V_BDROPC",
    "wol2scn1:WOL2ARE1:71:S_BWOLBA",
    "wol4scn1:WOL4ARE1:71:S_BWOLBA",
];
