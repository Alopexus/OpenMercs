//! **The campaign's box colliders, measured against what they draw** (`RULE`
//! 113, ADR 0234; the owner's flight of `mou1scn1`, 2026-12-06: the dish's
//! arms "a bit janky", fixed "for enhanced and classic").
//!
//! Both original builds box a kind-0 or kind-1 node by its vertices' world
//! box (`mercs_app::turned_boxes` has the reads), for shots, a Mech's
//! movement and the support alike. This is the census of every such box in
//! the 108 scenes, as a flight under Enhanced's column assembles its world
//! (`world_repair::options`): for each piece, the share of its box its
//! drawn mesh's convex hull fills, whether the mesh is closed, the largest
//! free gap from each face of the box in to the mesh, and how much of the
//! box a Mech walking on the ground under it is stopped in though nothing is
//! drawn there (for a 14 m body, and for the simulation's own: a Mech is
//! swept as a segment at its `MGEO` field 0 over its feet, lengthened by its
//! radius). Sorted by that walkable empty volume.
//!
//! Archive tests: `MERCS_PRJ` names the archive. `SLENDER_BOXES_DUMP=<dir>`
//! writes the table (`pieces.tsv`).
//!
//! ```text
//! cargo test --release -p mercs-session --test slender_boxes -- --ignored --nocapture
//! ```

use std::collections::HashMap;
use std::fmt::Write as _;

use mercs_app::slender_boxes::{self, SlenderBoxes};
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::rules::FlightRules;
use mercs_sim::movement::Vector3;

/// A scene's closure: each resource's name and bytes.
type Closure = Vec<(String, Vec<u8>)>;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The scene's world as a flight under `ruleset` assembles it, its slender
/// boxes measured as `slender` says.
fn world(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
    ruleset: Ruleset,
    slender: SlenderBoxes,
) -> MissionWorld {
    let rules = FlightRules::of(ruleset);
    let options = mercs_app::world_repairs::AssembleOptions {
        slender_boxes: slender,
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

/// The drawn mesh's lowest and highest point over each cell of an
/// `n`-square grid on the box's footprint (`f32::MAX`/`MIN` where nothing is
/// drawn over the cell's centre).
fn columns(
    triangles: &[[Vector3; 3]],
    min: Vector3,
    max: Vector3,
    n: usize,
) -> (Vec<f32>, Vec<f32>) {
    let (du, dv) = ((max.x - min.x) / n as f32, (max.z - min.z) / n as f32);
    let mut low = vec![f32::MAX; n * n];
    let mut high = vec![f32::MIN; n * n];
    for [a, b, c] in triangles {
        let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if area.abs() <= f32::EPSILON {
            continue;
        }
        let cell = |value: f32, origin: f32, step: f32| -> usize {
            if step <= 0.0 {
                0
            } else {
                (((value - origin) / step).floor().max(0.0) as usize).min(n - 1)
            }
        };
        let (x0, x1) = (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
        let (z0, z1) = (a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z));
        for i in cell(x0, min.x, du)..=cell(x1, min.x, du) {
            for j in cell(z0, min.z, dv)..=cell(z1, min.z, dv) {
                let (x, z) = (min.x + (i as f32 + 0.5) * du, min.z + (j as f32 + 0.5) * dv);
                let w0 = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
                let w1 = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let y = w0 * a.y + w1 * b.y + w2 * c.y;
                let k = i * n + j;
                low[k] = low[k].min(y);
                high[k] = high[k].max(y);
            }
        }
    }
    (low, high)
}

/// **Where a body walking on the ground under the box is stopped by the box
/// though nothing is drawn there**: the floor area (square metres) of the
/// cells of a grid on the box's footprint where the point the sweep tests
/// (`height` over the ground, the ground the highest surface under the
/// drawn mesh's underside there) is inside the box and outside the drawn
/// mesh's convex hull; and the box's volume outside the hull (cubic metres).
fn walkable(
    world: &MissionWorld,
    triangles: &[[Vector3; 3]],
    shape: &slender_boxes::Shape,
    height: f32,
) -> (f64, f64) {
    let (min, max) = (shape.min, shape.max);
    let n = 48;
    let (low, high) = columns(triangles, min, max, n);
    let hull = slender_boxes::Hull::of(triangles);
    let (du, dv) = ((max.x - min.x) / n as f32, (max.z - min.z) / n as f32);
    let cell_m2 = f64::from(du) * f64::from(dv) / 1e4;
    let mut area = 0.0;
    for i in 0..n {
        for j in 0..n {
            let k = i * n + j;
            let (x, z) = (min.x + (i as f32 + 0.5) * du, min.z + (j as f32 + 0.5) * dv);
            let under = if low[k] <= high[k] { low[k] } else { max.y };
            let ground = world.support.height_below(x, z, under - 1.0);
            let body = ground + height;
            if body < min.y || body > max.y || ground >= max.y {
                continue;
            }
            let point = Vector3 { x, y: body, z };
            if hull.as_ref().is_some_and(|h| h.contains(point)) {
                continue;
            }
            area += cell_m2;
        }
    }
    let empty = (shape.box_volume() - shape.hull_volume).max(0.0) / 1e6;
    (area, empty)
}

/// One box collider, measured.
struct Piece {
    scene: String,
    pair: (String, i16),
    poly: String,
    kind: i16,
    moved: bool,
    turned: bool,
    copies: usize,
    shape: slender_boxes::Shape,
    walk14: (f64, f64),
    walk_body: (f64, f64),
    selected: bool,
    /// What its box rests on, in the drawn world (`RULE` 113's second
    /// step): the reach of the slender pieces the share selects, and the
    /// first other collider under it, by its key and `POLY` name.
    rest: slender_boxes::Rest,
    under: String,
}

/// **Every kind-0 and kind-1 box collider in the 108 scenes, measured**
/// (the census `RULE` 113's predicate was placed by). Each piece's hull
/// share, closure, free gaps and walkable empty space under a 14 m body and
/// the Catapult's, sorted by the Catapult's walkable empty volume; and which
/// the rule selects.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_campaigns_slender_boxes() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let dump = std::env::var("SLENDER_BOXES_DUMP").ok();
    // The simulation's body: the Catapult the owner flew, and the Atlas.
    let mut bodies = String::new();
    let mut body = 0.0f32;
    for chassis in ["catapult", "atlas", "flea"] {
        if let Some(data) = mercs_assets::mission_runtime::chassis_actor_data(&bytes, chassis) {
            let _ = writeln!(
                bodies,
                "{chassis}: MGEO field 0 (the sweep's height over the feet) {:.2} m, radius {:.2} m",
                data.vertical_extent / 100.0,
                data.collision_radius / 100.0
            );
            if chassis == "catapult" {
                body = data.vertical_extent;
            }
        }
    }
    print!("{bodies}");
    assert!(body > 0.0, "the Catapult's body");
    let mut pieces: Vec<Piece> = Vec::new();
    // The 108 mission scenes, then every MercNet map beside the archive
    // laid under it as a net game lays it (`freb_bridges`' census).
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
    let scenes: Vec<String> = worlds.iter().map(|(scene, _)| scene.clone()).collect();
    for (scene, closure) in &worlds {
        let closure = closure.as_slice();
        let boxed = world(&bytes, closure, Ruleset::ENHANCED, SlenderBoxes::Boxed);
        let drawn_world = world(&bytes, closure, Ruleset::ENHANCED, SlenderBoxes::Drawn);
        let classic = world(&bytes, closure, Ruleset::CLASSIC, SlenderBoxes::Drawn);
        let selected_keys = |w: &MissionWorld| -> Vec<(String, i16)> {
            w.slender_boxes
                .iter()
                .map(|&i| w.scenery_keys[i].clone())
                .collect()
        };
        assert_eq!(
            selected_keys(&drawn_world),
            selected_keys(&classic),
            "{scene}: both presets select the same pieces"
        );
        assert!(boxed.slender_boxes.is_empty());
        let selected = selected_keys(&drawn_world);
        let names = placements(&bytes, closure);
        // The slender pieces the share selects (the second step's carried
        // pieces join `slender_boxes` after them and are not among these).
        let lean: Vec<usize> = drawn_world
            .slender_boxes
            .iter()
            .copied()
            .filter(|&i| {
                slender_boxes::measure(&drawn(&drawn_world, &drawn_world.scenery_keys[i]))
                    .is_some_and(|s| slender_boxes::selects(&s))
            })
            .collect();
        let mut copies: HashMap<&(String, i16), usize> = HashMap::new();
        for key in &boxed.scenery_keys {
            *copies.entry(key).or_insert(0) += 1;
        }
        for (i, target) in boxed.scenery.iter().enumerate() {
            let pair = &boxed.scenery_keys[i];
            let turned = boxed.turned_boxes.contains(&i);
            if target.polygons.is_some() && !turned {
                continue;
            }
            let Some((poly, kind)) = names.get(pair).cloned() else {
                continue;
            };
            if !matches!(kind, 0 | 1) {
                continue;
            }
            let triangles = drawn(&boxed, pair);
            let Some(shape) = slender_boxes::measure(&triangles) else {
                continue;
            };
            let moved = boxed.path_tasks.iter().any(|task| {
                task.resource.eq_ignore_ascii_case(&pair.0) && task.subtree.contains(&pair.1)
            });
            let rest = slender_boxes::rest(
                i,
                &drawn_world.scenery,
                &drawn_world.scenery_polygons,
                &lean,
            );
            let under = rest.under.map_or_else(String::new, |j| {
                let key = &drawn_world.scenery_keys[j];
                let poly = names.get(key).map_or("?", |(n, _)| n.as_str());
                format!("{}:{}:{poly}", key.0, key.1)
            });
            pieces.push(Piece {
                rest,
                under,
                scene: scene.clone(),
                pair: pair.clone(),
                poly,
                kind,
                moved,
                turned,
                copies: copies.get(pair).copied().unwrap_or(1),
                walk14: walkable(&boxed, &triangles, &shape, 1_400.0),
                walk_body: walkable(&boxed, &triangles, &shape, body),
                shape,
                selected: selected.contains(pair),
            });
        }
    }
    pieces.sort_by(|a, b| {
        b.walk_body
            .0
            .total_cmp(&a.walk_body.0)
            .then(a.shape.hull_share().total_cmp(&b.shape.hull_share()))
    });
    let mut table = String::from(
        "scene\tresource\tkey\tpoly\tkind\tmoved\tturned\tcopies\tsize_m\thull_share\tclosed\t\
         enclosed_m3\tcovered\tgap_x\tgap_y_floor\tgap_y_top\tgap_z\twalk14_m2\tempty_m3\t\
         walk_body_m2\tempty_m3\tselected\treach_m\tunder\tgrounded\n",
    );
    for p in &pieces {
        let s = &p.shape;
        let _ = writeln!(
            table,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}x{:.1}x{:.1}\t{:.4}\t{}\t{:.0}\t{:.3}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t\
             {:.0}\t{:.0}\t{:.0}\t{:.0}\t{}\t{}\t{}\t{}",
            p.scene,
            p.pair.0,
            p.pair.1,
            p.poly,
            p.kind,
            u8::from(p.moved),
            u8::from(p.turned),
            p.copies,
            (s.max.x - s.min.x) / 100.0,
            (s.max.y - s.min.y) / 100.0,
            (s.max.z - s.min.z) / 100.0,
            s.hull_share(),
            u8::from(s.closed),
            s.enclosed_volume / 1e6,
            s.covered,
            s.gaps[0].max(s.gaps[1]) / 100.0,
            s.gaps[2] / 100.0,
            s.gaps[3] / 100.0,
            s.gaps[4].max(s.gaps[5]) / 100.0,
            p.walk14.0,
            p.walk14.1,
            p.walk_body.0,
            p.walk_body.1,
            u8::from(p.selected),
            p.rest
                .reach
                .map_or_else(|| "-".to_owned(), |d| format!("{:.2}", d / 100.0)),
            if p.under.is_empty() {
                "-"
            } else {
                p.under.as_str()
            },
            u8::from(p.rest.grounded),
        );
    }
    if let Some(dir) = &dump {
        std::fs::write(format!("{dir}/pieces.tsv"), &table).expect("the table");
        std::fs::write(format!("{dir}/bodies.txt"), &bodies).expect("the bodies");
    }
    for line in table.lines().take(41) {
        println!("{line}");
    }
    let scenes_with: std::collections::BTreeSet<&str> =
        pieces.iter().map(|p| p.scene.as_str()).collect();
    println!(
        "census: {} box colliders of kind 0 or 1 in {} of {} scenes; {} closed; {} with a hull share under 0.10, \
         {} under 0.05",
        pieces.len(),
        scenes_with.len(),
        scenes.len(),
        pieces.iter().filter(|p| p.shape.closed).count(),
        pieces
            .iter()
            .filter(|p| p.shape.hull_share() < 0.10)
            .count(),
        pieces
            .iter()
            .filter(|p| p.shape.hull_share() < 0.05)
            .count(),
    );
    let mut lean: Vec<&Piece> = pieces
        .iter()
        .filter(|p| p.shape.hull_share() < 0.25)
        .collect();
    lean.sort_by(|a, b| a.shape.hull_share().total_cmp(&b.shape.hull_share()));
    println!("the leanest (hull share under 0.25), by share:");
    for p in lean {
        println!(
            "  {} {}:{} {} kind {} share {:.4} closed {} moved {} turned {} walk(catapult) {:.0} m2, empty {:.0} m3, selected {}",
            p.scene,
            p.pair.0,
            p.pair.1,
            p.poly,
            p.kind,
            p.shape.hull_share(),
            p.shape.closed,
            p.moved,
            p.turned,
            p.walk_body.0,
            p.walk_body.1,
            p.selected
        );
    }
    // **The second step: a piece the slender pieces carry.** Every piece
    // within 50 m of a slender piece's drawn corner, and every closed piece
    // with a volume that rests on nothing at all.
    let candidate = |p: &Piece| {
        p.shape.closed
            && p.shape.enclosed_volume != 0.0
            && !p.moved
            && !p.turned
            && !slender_boxes::selects(&p.shape)
    };
    let row = |p: &Piece| {
        format!(
            "  {} {}:{} {} kind {} share {:.4} closed {} volume {:.0} m3 box y {:.1}..{:.1} m reach {} under {} grounded {} carried {} selected {}",
            p.scene,
            p.pair.0,
            p.pair.1,
            p.poly,
            p.kind,
            p.shape.hull_share(),
            p.shape.closed,
            p.shape.enclosed_volume / 1e6,
            p.shape.min.y / 100.0,
            p.shape.max.y / 100.0,
            p.rest
                .reach
                .map_or_else(|| "-".to_owned(), |d| format!("{:.2} m", d / 100.0)),
            if p.under.is_empty() {
                "-"
            } else {
                p.under.as_str()
            },
            p.rest.grounded,
            candidate(p) && slender_boxes::carried(&p.rest),
            p.selected
        )
    };
    println!("within 50 m of a slender piece's drawn corner:");
    for p in pieces
        .iter()
        .filter(|p| p.rest.reach.is_some_and(|d| d <= 5_000.0))
    {
        println!("{}", row(p));
    }
    let candidates: Vec<&Piece> = pieces.iter().filter(|p| candidate(p)).collect();
    let floating: Vec<&&Piece> = candidates
        .iter()
        .filter(|p| p.rest.under.is_none() && !p.rest.grounded)
        .collect();
    println!(
        "{} closed pieces with a volume, standing, not slender; {} rest on neither the ground nor another collider (within {} m), these:",
        candidates.len(),
        floating.len(),
        slender_boxes::CARRY_REACH / 100.0
    );
    for p in &floating {
        println!("{}", row(p));
    }
    let mut carried: Vec<String> = candidates
        .iter()
        .filter(|p| slender_boxes::carried(&p.rest))
        .map(|p| format!("{}:{}:{}", p.scene, p.pair.0, p.poly))
        .collect();
    carried.sort();
    println!(
        "carried by the slender pieces ({}): {carried:?}",
        carried.len()
    );
    let mut chosen: Vec<String> = pieces
        .iter()
        .filter(|p| p.selected)
        .map(|p| format!("{}:{}:{}", p.scene, p.pair.0, p.poly))
        .collect();
    chosen.sort();
    println!("selected under RULE 113 ({}): {chosen:?}", chosen.len());
    // The gap the threshold sits in: the leanest selected piece's share
    // and the leanest closed piece's left out.
    let most = pieces
        .iter()
        .filter(|p| slender_boxes::selects(&p.shape) && p.selected)
        .map(|p| p.shape.hull_share())
        .fold(0.0f64, f64::max);
    let next = pieces
        .iter()
        .filter(|p| !p.selected && p.shape.closed && p.shape.enclosed_volume != 0.0)
        .map(|p| p.shape.hull_share())
        .fold(1.0f64, f64::min);
    println!(
        "the threshold {} sits between the selected's greatest share {most:.4} and the next closed piece's {next:.4}",
        slender_boxes::SLENDER_SHARE
    );
    assert!(most < slender_boxes::SLENDER_SHARE && slender_boxes::SLENDER_SHARE < next);
    assert_eq!(
        carried,
        ["mou1scn1:MOU1ARE1:S_1FOCAL"],
        "the dish's mount, and nothing else"
    );
    assert_eq!(
        chosen,
        [
            "mou1scn1:MOU1ARE1:S_1FOCAL",
            "mou1scn1:MOU1ARE1:S_1FOCLA",
            "mou1scn1:MOU1ARE1:S_1FOCLB",
            "mou1scn1:MOU1ARE1:S_1FOCLC",
            "mou1scn1:MOU1ARE1:S_1FOCLD",
        ],
        "the dish's four arms and their mount, and nothing else"
    );
}
