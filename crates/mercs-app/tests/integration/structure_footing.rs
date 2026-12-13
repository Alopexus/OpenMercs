//! **`sig2scn1`'s power plant stands on the ground** (wave 5, W10;
//! `mercs_app::world_repairs::SETTLEMENTS`, `Rules::structure_footing`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration structure_footing:: -- --ignored --nocapture
//! ```
//!
//! The owner's flight note of 2026-10-18: "two nuclear reactors and the power
//! transformer on sig2scn1 are floating just a little bit above the ground
//! ... we should fix it and have them properly settled on the ground", and
//! "yes, they should be fixed for classic too." `sig2are2` places its two
//! cooling towers, its transformer and their stubs at `-858` in a block at
//! `y = 1000`, so their bases stand 142 units (1.42 m; the transformer's 139)
//! over the floor in both archives. The correction lowers the block's six
//! roots by 142 before the world is built; their wrecks and smoke cards hang
//! from them and follow.
//!
//! **Every other structure the stage 6 census finds off the ground** (W11;
//! his Q20 of stage 5, "check through the maps to find any other floating
//! structures and properly settle them upon the ground also", and his Q4,
//! buz1's headquarters and power supply, "in both classic and enhanced
//! modes"): 68 roots in sixteen more resources, each lowered by its own
//! drop with its destroyed form, at `Footings::Census`; `Footings::Sig2`
//! keeps W10's plant alone, for a recording made before `RULE` version 33.
//!
//! **And two of the census's doubtful rows** (W13; his Q14 of stage 6, "yes,
//! the wol trees and gra1's boat need to be settled."): wol1's two trees
//! 1.76 m up, wol3's two and wol5's three 11.76 m up, and gra1's boat 73 cm
//! up, at `Footings::Doubtful` (the default); `Footings::Census` keeps
//! W11's table, for a recording made at `RULE` version 33 or 34.
use std::collections::{BTreeMap, HashMap};

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::{AssembleOptions, Footings, SETTLEMENTS};
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::MissionRuntime;

fn scene(bytes: &[u8], name: &str, options: AssembleOptions) -> MissionWorld {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    world::assemble_with(bytes, &closure, options)
}

/// The corrected world with the structures as authored: the one option
/// apart.
fn authored_plant() -> AssembleOptions {
    AssembleOptions {
        settle_structures: Footings::Authored,
        ..AssembleOptions::default()
    }
}

/// The corrected world with sig2's plant alone settled, as a recording made
/// at `RULE` version 31 or 32 flew it.
fn sig2_alone() -> AssembleOptions {
    AssembleOptions {
        settle_structures: Footings::Sig2,
        ..AssembleOptions::default()
    }
}

const PLANT: &str = "SIG2ARE2";

/// The world-space box of a placement's drawn faces, if it draws any.
fn drawn_box(world: &MissionWorld, key: i16) -> Option<([f32; 3], [f32; 3])> {
    let range = world.placement_faces.get(&(PLANT.to_owned(), key))?.clone();
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for face in &world.faces[range] {
        for corner in &face.positions[..face.corners] {
            for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                lo[axis] = lo[axis].min(value);
                hi[axis] = hi[axis].max(value);
            }
        }
    }
    Some((lo, hi))
}

/// **The towers and the stubs land flush, the transformer 3 units under
/// the floor; all eleven placements move down by exactly 142 and nothing
/// else moves.** The control: as authored, the towers' and the stubs' lowest
/// vertex stands at 142, the transformer's at 139.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_power_plant_stands_on_the_ground() {
    let bytes = archive();
    let settled = scene(&bytes, "sig2scn1", AssembleOptions::default());
    let authored = scene(&bytes, "sig2scn1", authored_plant());
    assert!(authored.settled.is_empty());
    let mut moved: Vec<(i16, String)> = settled
        .settled
        .iter()
        .map(|s| {
            assert_eq!(s.resource, PLANT);
            assert_eq!(
                s.shift,
                [0.0, -142.0, 0.0],
                "{}#{} {}",
                s.resource,
                s.key,
                s.poly
            );
            (s.key, s.poly.clone())
        })
        .collect();
    moved.sort();
    println!("settled: {moved:?}");
    assert_eq!(
        moved.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
        (0..=10).collect::<Vec<i16>>(),
        "the block's eleven placements"
    );
    for (key, poly) in &moved {
        let a = authored.placement_origins.get(&(PLANT.to_owned(), *key));
        let s = settled.placement_origins.get(&(PLANT.to_owned(), *key));
        println!("#{key} {poly}: origin {a:?} -> {s:?}");
        if let (Some(a), Some(s)) = (a, s) {
            assert_eq!([a[0], a[1] - 142.0, a[2]], *s, "#{key}");
        }
        match (drawn_box(&authored, *key), drawn_box(&settled, *key)) {
            (Some((alo, ahi)), Some((slo, shi))) => {
                println!(
                    "  drawn y {:.1}..{:.1} -> {:.1}..{:.1}",
                    alo[1], ahi[1], slo[1], shi[1]
                );
                for axis in [0, 2] {
                    assert_eq!((alo[axis], ahi[axis]), (slo[axis], shi[axis]), "#{key}");
                }
                assert!((alo[1] - 142.0 - slo[1]).abs() < 1e-3, "#{key}");
                assert!((ahi[1] - 142.0 - shi[1]).abs() < 1e-3, "#{key}");
            }
            (None, None) => println!("  draws nothing (the unbound smoke cards)"),
            other => panic!("#{key}: drawn in one world only: {other:?}"),
        }
    }
    let lowest = |world: &MissionWorld, key: i16| drawn_box(world, key).expect("drawn").0[1];
    for key in [0, 1, 2, 6, 7] {
        assert_eq!(lowest(&authored, key), 142.0, "#{key} authored");
        assert_eq!(lowest(&settled, key), 0.0, "#{key} settled");
    }
    assert_eq!(lowest(&authored, 3), 139.0, "the transformer authored");
    assert_eq!(lowest(&settled, 3), -3.0, "the transformer settled");

    // Nothing of any other placement moves: its faces, its body, its
    // colliders.
    for (pair, range) in &authored.placement_faces {
        if pair.0 == PLANT {
            continue;
        }
        assert_eq!(
            authored.faces[range.clone()],
            settled.faces[settled.placement_faces[pair].clone()],
            "{pair:?}"
        );
    }
    for (pair, body) in &authored.bodies {
        if pair.0 != PLANT {
            assert_eq!(Some(body), settled.bodies.get(pair), "{pair:?}");
        }
    }
    assert_eq!(authored.scenery.len(), settled.scenery.len());
    let mut plant_colliders = 0;
    for (index, key) in authored.scenery_keys.iter().enumerate() {
        assert_eq!(key, &settled.scenery_keys[index]);
        if key.0 == PLANT {
            plant_colliders += 1;
            let (a, s) = (&authored.scenery[index], &settled.scenery[index]);
            println!("collider {key:?}: {a:?} -> {s:?}");
        } else {
            assert_eq!(
                format!("{:?}", authored.scenery[index]),
                format!("{:?}", settled.scenery[index]),
                "{key:?}"
            );
        }
    }
    println!("{plant_colliders} of the plant's colliders moved");

    // The relief's masks: the boxes and spheres are shapes on the ground
    // plane, so they do not move; a face the settlement lays at exactly
    // y = 0 counts as a road, inside the plant's own boxes.
    let mask_a = mercs_app::relief_masks::from_world(&authored);
    let mask_s = mercs_app::relief_masks::from_world(&settled);
    println!(
        "masks authored {:?}; settled {:?}",
        mask_a.inputs.counts(),
        mask_s.inputs.counts()
    );
    assert_eq!(mask_a.inputs.boxes, mask_s.inputs.boxes);
    assert_eq!(mask_a.inputs.spheres, mask_s.inputs.spheres);
    assert_eq!(mask_a.spheres_off_the_floor, mask_s.spheres_off_the_floor);
    let inside_a_box = |x: f64, z: f64| {
        mask_s.inputs.boxes.iter().any(|b| {
            x >= b.min[0] - 1.0 && x <= b.max[0] + 1.0 && z >= b.min[1] - 1.0 && z <= b.max[1] + 1.0
        })
    };
    for road in &mask_s.inputs.roads {
        if !mask_a.inputs.roads.contains(road) {
            for corner in road {
                assert!(
                    inside_a_box(corner[0], corner[1]),
                    "a new road corner {corner:?} outside every box"
                );
            }
        }
    }
}

/// **Under `Footings::Sig2` (a recording made at `RULE` version 31 or 32),
/// over every mission scene only `sig2scn1`'s plant moves**: every other
/// scene's world is the same with the option or without it, and `sig2scn1`
/// moves only `sig2are2`'s eleven placements, by -142 in `y`. W11's
/// generalised table gives sig2 exactly what W10's did.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn only_the_power_plant_settles_over_every_scene() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let mut moved_total = 0;
    for name in &scenes {
        let settled = scene(&bytes, name, sig2_alone());
        let authored = scene(&bytes, name, authored_plant());
        moved_total += settled.settled.len();
        let mut differing = 0;
        for (pair, origin) in &authored.placement_origins {
            let other = settled.placement_origins[pair];
            if other != *origin {
                assert_eq!(pair.0, PLANT, "{name}: {pair:?} moved");
                assert_eq!(
                    [origin[0], origin[1] - 142.0, origin[2]],
                    other,
                    "{name}: {pair:?}"
                );
                differing += 1;
            }
        }
        assert_eq!(
            authored.placement_origins.len(),
            settled.placement_origins.len()
        );
        if name.eq_ignore_ascii_case("sig2scn1") {
            assert_eq!(settled.settled.len(), 11, "{name}");
            println!(
                "{name}: {differing} drawn placements moved, {} settled",
                settled.settled.len()
            );
        } else {
            assert!(settled.settled.is_empty(), "{name}");
            assert_eq!(differing, 0, "{name}");
            assert_eq!(authored.faces, settled.faces, "{name}: the faces");
            assert_eq!(
                format!("{:?}{:?}", authored.support, authored.scenery),
                format!("{:?}{:?}", settled.support, settled.scenery),
                "{name}: the support and the colliders"
            );
        }
    }
    assert_eq!(
        moved_total, 11,
        "sig2are2's eleven placements, and no others"
    );
}

/// `sig2scn1`'s runtime over a world built with `options`, and its statics.
fn mission(
    bytes: &[u8],
    options: AssembleOptions,
) -> (MissionRuntime, Vec<assembly::PlacedStatic>, MissionWorld) {
    mission_of(bytes, "sig2scn1", options)
}

/// `name`'s runtime over a world built with `options`, and its statics.
fn mission_of(
    bytes: &[u8],
    name: &str,
    options: AssembleOptions,
) -> (MissionRuntime, Vec<assembly::PlacedStatic>, MissionWorld) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .unwrap_or_else(|| panic!("{name} assembles"));
    measure_actors(bytes, &mut runtime, &report);
    let world = world::assemble_with(bytes, &closure, options);
    world.install(&mut runtime, &report.statics);
    (runtime, report.statics, world)
}

/// **The two turrets beside the towers keep their spawns and the ground
/// under them; the plant's statics stand where it is built.** The `TURRETB`
/// actors (AI 5 and 7, at about (16200, 101300) and (22000, 101300)) stand
/// on the floor between and beside the towers. The statics' positions (what
/// a seeker steers at, what the target pane names) follow their placements
/// down; every other static's is untouched.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_turrets_keep_their_ground_and_the_plants_statics_follow_it() {
    let bytes = archive();
    let (settled, statics, world_s) = mission(&bytes, AssembleOptions::default());
    let (authored, _, _) = mission(&bytes, authored_plant());
    let mut turrets = 0;
    for (index, (s, a)) in settled.ai.iter().zip(&authored.ai).enumerate() {
        assert_eq!(s.mech.position, a.mech.position, "AI {index}'s spawn");
        let p = s.mech.position;
        let (hs, ha) = (
            settled.support.height_at(p.x, p.z, p.y + 1_000.0),
            authored.support.height_at(p.x, p.z, p.y + 1_000.0),
        );
        assert_eq!(hs, ha, "AI {index}'s ground");
        let near = (p.x - 19_000.0).abs() < 5_000.0 && (p.z - 101_300.0).abs() < 2_000.0;
        if near {
            turrets += 1;
            println!(
                "AI {index} (class {}) at ({:.0}, {:.0}, {:.0}), the ground {hs:.1} both ways",
                s.mech.spec.actor_class, p.x, p.y, p.z
            );
        }
    }
    assert!(turrets >= 2, "the two turrets beside the towers");
    let settled_keys: HashMap<i16, String> = world_s
        .settled
        .iter()
        .map(|s| (s.key, s.poly.clone()))
        .collect();
    let mut plant = 0;
    for placed in &statics {
        let (s, a) = (
            settled.world.position(placed.handle).expect("placed"),
            authored.world.position(placed.handle).expect("placed"),
        );
        if placed.resource == PLANT && settled_keys.contains_key(&placed.placement_key) {
            plant += 1;
            println!(
                "{} #{} ({}): y {:.1} -> {:.1}",
                placed.name, placed.placement_key, settled_keys[&placed.placement_key], a.y, s.y
            );
            assert_eq!((s.x, s.z), (a.x, a.z));
            assert_eq!(s.y, a.y - 142.0);
        } else {
            assert_eq!(
                s, a,
                "{} {}#{}",
                placed.name, placed.resource, placed.placement_key
            );
        }
    }
    assert!(
        plant >= 3,
        "the two towers and the transformer at least: {plant}"
    );
}

/// The world-space box of `(resource, key)`'s drawn faces, and the corners
/// within 30 units of its lowest one (its drawn bottom), if it draws any.
fn bottom(world: &MissionWorld, resource: &str, key: i16) -> Option<(Bounds, Vec<[f32; 3]>)> {
    let range = world
        .placement_faces
        .get(&(resource.to_owned(), key))?
        .clone();
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    let mut corners = Vec::new();
    for face in &world.faces[range] {
        for c in &face.positions[..face.corners] {
            corners.push([c.x, c.y, c.z]);
            for (axis, value) in [c.x, c.y, c.z].into_iter().enumerate() {
                lo[axis] = lo[axis].min(value);
                hi[axis] = hi[axis].max(value);
            }
        }
    }
    if corners.is_empty() {
        return None;
    }
    corners.retain(|c| c[1] <= lo[1] + 30.0);
    Some(((lo, hi), corners))
}

type Bounds = ([f32; 3], [f32; 3]);

/// The ground under `(x, z)` for a point at `y`: of the floor plane (0) and
/// every kind-5 polygon over the point, the height nearest `y`, as the stage
/// 6 census measured it.
fn ground_under(polygons: &[[mercs_sim::movement::Vector3; 3]], x: f32, z: f32, y: f32) -> f32 {
    let mut best = 0.0f32;
    for t in polygons {
        let [a, b, c] = t;
        let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
        if d.abs() < 1e-6 {
            continue;
        }
        let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
        let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
        let w = 1.0 - u - v;
        if u < -1e-4 || v < -1e-4 || w < -1e-4 {
            continue;
        }
        let h = u * a.y + v * b.y + w * c.y;
        if (h - y).abs() < (best - y).abs() {
            best = h;
        }
    }
    best
}

/// **Every structure the table names settles by its own drop, in both
/// archives' authoring, and nothing else moves** (W11): over all 108
/// mission scenes, the default world against `AssembleOptions::AUTHORED`
/// differs in placement origins exactly where the table's roots, their
/// stubs and everything hung from them are, each by `(0, -drop, 0)`; every
/// one of the table's 79 roots (W13's wol trees and gra1's boat among them)
/// settles in some scene; a scene whose closure
/// holds no entry of the table is the same face for face, support polygon
/// for support polygon and collider for collider with the footing authored
/// or not. Each root's drawn bottom is printed authored and settled against
/// the ground under it (the floor or the archive's sheet), with its box, and
/// its least gap once settled must lie within the model's own few units of
/// the ground.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_listed_structure_settles_and_nothing_else_moves() {
    use mercs_formats::bwd_scene::PlacementSpace;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let mut roots_seen: BTreeMap<(String, i16), Vec<String>> = BTreeMap::new();
    let mut moved_total = 0usize;
    let mut settled_scenes = Vec::new();
    for name in &scenes {
        let closure = assembly::closure_of(&resources, name);
        // buz1's mesa as authored on both sides (W12 lowers it, and
        // `buz1_mesa::` measures that): the footings alone apart.
        let settled = world::assemble_with(
            &bytes,
            &closure,
            AssembleOptions {
                buz1_mesa: mercs_app::buz1_mesa::Mesa::Authored,
                buz1_overlaps: mercs_app::buz1_mesa::Overlaps::Authored,
                ..AssembleOptions::default()
            },
        );
        let authored = world::assemble_with(&bytes, &closure, AssembleOptions::AUTHORED);
        // What should move, and by how much: every placement with geometry
        // whose nearest lowered ancestor (itself included) is a root or a
        // stub of the table.
        let mut expected: HashMap<(String, i16), f32> = HashMap::new();
        let mut roots_here: Vec<(String, i16, i32)> = Vec::new();
        for resource in mercs_assets::scene::resolve_closure(&closure) {
            let entries: Vec<_> =
                mercs_app::world_repairs::settlements(&resource.name, Footings::Doubtful).collect();
            if entries.is_empty() {
                continue;
            }
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            let upper = resource.name.to_ascii_uppercase();
            let index_of = |key: i16| {
                resolved
                    .placements
                    .iter()
                    .position(|p| p.record.authored_instance_key == key)
                    .unwrap_or_else(|| panic!("{name}: {upper}#{key} is not in the archive"))
            };
            let mut drops: HashMap<usize, i32> = HashMap::new();
            for root in entries.iter().flat_map(|e| e.roots) {
                drops.insert(index_of(root.key), root.drop);
                if let Some(stub) = root.stub {
                    drops.insert(index_of(stub.key), root.drop);
                }
                roots_here.push((upper.clone(), root.key, root.drop));
                roots_seen
                    .entry((upper.clone(), root.key))
                    .or_default()
                    .push(name.clone());
            }
            for (index, placement) in resolved.placements.iter().enumerate() {
                if placement.record.geometry_id <= 0 {
                    continue;
                }
                let mut at = index;
                let mut drop = None;
                for _ in 0..=resolved.placements.len() {
                    if let Some(d) = drops.get(&at) {
                        drop = Some(*d);
                        break;
                    }
                    match resolved.placements[at].space {
                        PlacementSpace::ParentInstance { placement } => at = placement,
                        _ => break,
                    }
                }
                if let Some(drop) = drop {
                    expected.insert(
                        (upper.clone(), placement.record.authored_instance_key),
                        drop as f32,
                    );
                }
            }
        }
        // The two worlds draw the same placements but for what the other
        // options restore (the road line, the billboard): compare the ones
        // both draw.
        let mut differing = 0usize;
        let mut in_world = 0usize;
        for (pair, origin) in &authored.placement_origins {
            let Some(&other) = settled.placement_origins.get(pair) else {
                continue;
            };
            in_world += usize::from(expected.contains_key(pair));
            match expected.get(pair) {
                Some(drop) => {
                    assert_eq!(
                        (origin[0], origin[2]),
                        (other[0], other[2]),
                        "{name}: {pair:?}"
                    );
                    assert!(
                        (origin[1] - drop - other[1]).abs() < 1e-3,
                        "{name}: {pair:?} moved {} for a drop of {drop}",
                        other[1] - origin[1]
                    );
                    differing += 1;
                }
                None => assert_eq!(*origin, other, "{name}: {pair:?} moved"),
            }
        }
        for pair in settled.placement_origins.keys() {
            if !authored.placement_origins.contains_key(pair) {
                assert!(
                    !expected.contains_key(pair),
                    "{name}: {pair:?} drawn only settled"
                );
            }
        }
        assert_eq!(
            differing, in_world,
            "{name}: every expected placement moved"
        );
        assert_eq!(
            settled.settled.len(),
            expected.len(),
            "{name}: the load log's count"
        );
        moved_total += differing;
        if roots_here.is_empty() {
            assert!(settled.settled.is_empty(), "{name}");
            let footing_authored = scene(&bytes, name, authored_plant());
            assert_eq!(footing_authored.faces, settled.faces, "{name}: the faces");
            assert_eq!(
                format!(
                    "{:?}{:?}",
                    footing_authored.support, footing_authored.scenery
                ),
                format!("{:?}{:?}", settled.support, settled.scenery),
                "{name}: the support and the colliders"
            );
            continue;
        }
        settled_scenes.push(name.clone());
        println!("{name}: {differing} placements moved");
        let polygons = settled.support.polygons();
        for (resource, key, drop) in roots_here {
            let (Some((_, before)), Some(((lo, hi), after))) = (
                bottom(&authored, &resource, key),
                bottom(&settled, &resource, key),
            ) else {
                println!("  {resource}#{key}: draws nothing");
                continue;
            };
            let gaps = |corners: &[[f32; 3]]| {
                corners.iter().fold((f32::MAX, f32::MIN), |(a, b), c| {
                    let gap = c[1] - ground_under(polygons, c[0], c[2], c[1]);
                    (a.min(gap), b.max(gap))
                })
            };
            let (a_min, a_max) = gaps(&before);
            let (s_min, s_max) = gaps(&after);
            println!(
                "  {resource}#{key} (drop {drop}): box x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}; gap authored {a_min:.1}..{a_max:.1}, settled {s_min:.1}..{s_max:.1}",
                lo[0], hi[0], lo[1], hi[1], lo[2], hi[2]
            );
            assert!(
                (a_min - drop as f32).abs() < 4.0,
                "{name}: {resource}#{key}: the authored gap {a_min} is not the drop {drop}"
            );
            assert!(
                (-4.0..=1.0).contains(&s_min),
                "{name}: {resource}#{key}: settled, its least gap is {s_min}"
            );
        }
    }
    println!("scenes that settle: {settled_scenes:?}; {moved_total} placements moved");
    let table: usize = SETTLEMENTS.iter().map(|e| e.roots.len()).sum();
    assert_eq!(
        table, 79,
        "sig2's three roots, the census's 68 and the owner's doubtful 8"
    );
    for entry in &SETTLEMENTS {
        for root in entry.roots {
            let pair = (entry.resource.to_ascii_uppercase(), root.key);
            assert!(roots_seen.contains_key(&pair), "{pair:?} is in no scene");
        }
    }
    assert_eq!(roots_seen.len(), table, "every root, each in some scene");
}

/// **The wol trees and gra1's boat settle from their own table** (W13):
/// over all 108 mission scenes the default world (`Footings::Doubtful`)
/// against W11's (`Footings::Census`, a recording made at `RULE` version 33
/// or 34) differs in placement origins only on wol1scn1, wol3scn1,
/// wol5scn1 and gra1scn1, and there exactly at the trees, the boat, their
/// stubs and what hangs from them, each by its drop (176 on wol1, 1,176 on
/// wol3 and wol5, 73 for the boat); gra1's churches and tanks stand settled
/// in both; and every tree and the boat stands within a few units of the
/// ground under it, settled.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_trees_and_the_boat_settle_from_their_own_table() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let named = ["wol1scn1", "wol3scn1", "wol5scn1", "gra1scn1"];
    for name in &scenes {
        if named.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            continue;
        }
        let closure = assembly::closure_of(&resources, name);
        let options = |settle_structures| AssembleOptions {
            settle_structures,
            buz1_mesa: mercs_app::buz1_mesa::Mesa::Authored,
            buz1_overlaps: mercs_app::buz1_mesa::Overlaps::Authored,
            ..AssembleOptions::default()
        };
        let older = world::assemble_with(&bytes, &closure, options(Footings::Census));
        let today = world::assemble_with(&bytes, &closure, options(Footings::Doubtful));
        assert_eq!(older.placement_origins, today.placement_origins, "{name}");
        assert_eq!(older.settled, today.settled, "{name}");
    }
    let census = |name: &str| {
        scene(
            &bytes,
            name,
            AssembleOptions {
                settle_structures: Footings::Census,
                ..AssembleOptions::default()
            },
        )
    };
    // (scene, resource, its roots and their stubs, the drop)
    type Case<'a> = (&'a str, &'a str, &'a [(i16, i16)], f32);
    let cases: [Case<'_>; 4] = [
        ("wol1scn1", "WOL1ARE1", &[(8, 7), (11, 10)], 176.0),
        ("wol3scn1", "WOL3ARE1", &[(17, 16), (20, 19)], 1_176.0),
        (
            "wol5scn1",
            "WOL5ARE1",
            &[(32, 31), (35, 34), (38, 37)],
            1_176.0,
        ),
        ("gra1scn1", "GRA1ARE1", &[(11, 10)], 73.0),
    ];
    for (name, resource, roots, drop) in cases {
        let older = census(name);
        let settled = scene(&bytes, name, AssembleOptions::default());
        let mut moved = Vec::new();
        for (pair, origin) in &older.placement_origins {
            let Some(other) = settled.placement_origins.get(pair) else {
                continue;
            };
            if origin != other {
                assert_eq!(pair.0, resource, "{name}: {pair:?} moved");
                assert_eq!((origin[0], origin[2]), (other[0], other[2]), "{name}");
                assert!(
                    (origin[1] - drop - other[1]).abs() < 1e-3,
                    "{name}: {pair:?} moved {}",
                    other[1] - origin[1]
                );
                moved.push(pair.1);
            }
        }
        moved.sort_unstable();
        for (root, stub) in roots {
            assert!(moved.contains(root), "{name}: #{root} did not move");
            assert!(moved.contains(stub), "{name}: stub #{stub} did not move");
        }
        assert_eq!(
            settled.settled.len() - older.settled.len(),
            moved.len(),
            "{name}: the load log's count"
        );
        let polygons = settled.support.polygons();
        for (root, _) in roots {
            let Some((_, corners)) = bottom(&settled, resource, *root) else {
                panic!("{name}: #{root} draws nothing");
            };
            let least = corners
                .iter()
                .map(|c| c[1] - ground_under(polygons, c[0], c[2], c[1]))
                .fold(f32::MAX, f32::min);
            println!("{name}: {resource}#{root} settled, its least gap {least:.1}");
            assert!((-4.0..=1.0).contains(&least), "{name}: #{root}: {least}");
        }
        println!("{name}: {} placements moved from W11's table", moved.len());
    }
}

/// **The settled structures' statics stand where their placements are
/// built, and every actor keeps its spawn and the ground under it** (W11):
/// on buz1scn1 (the headquarters and the power supply), med1scn1 (the
/// facility `mission_fight` flies beside), rog1scn1 (the reactors) and
/// tra1scn1 (the hangar and the power plant), each static of a settled
/// placement moves down by its drop and nothing else; every other static,
/// and every AI actor's spawn and support, is untouched.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_settled_statics_follow_and_the_actors_keep_their_ground() {
    let bytes = archive();
    for name in ["buz1scn1", "med1scn1", "rog1scn1", "tra1scn1"] {
        let (settled, statics, world_s) = mission_of(&bytes, name, AssembleOptions::default());
        let (authored, _, _) = mission_of(&bytes, name, authored_plant());
        for (index, (s, a)) in settled.ai.iter().zip(&authored.ai).enumerate() {
            assert_eq!(
                s.mech.position, a.mech.position,
                "{name}: AI {index}'s spawn"
            );
            let p = s.mech.position;
            assert_eq!(
                settled.support.height_at(p.x, p.z, p.y + 1_000.0),
                authored.support.height_at(p.x, p.z, p.y + 1_000.0),
                "{name}: AI {index}'s ground"
            );
        }
        let shift: HashMap<(String, i16), f32> = world_s
            .settled
            .iter()
            .map(|s| ((s.resource.clone(), s.key), s.shift[1]))
            .collect();
        let mut moved = 0;
        for placed in &statics {
            let (s, a) = (
                settled.world.position(placed.handle).expect("placed"),
                authored.world.position(placed.handle).expect("placed"),
            );
            match shift.get(&(placed.resource.clone(), placed.placement_key)) {
                Some(dy) => {
                    moved += 1;
                    println!(
                        "{name}: {} {}#{}: y {:.1} -> {:.1}",
                        placed.name, placed.resource, placed.placement_key, a.y, s.y
                    );
                    assert_eq!((s.x, s.z), (a.x, a.z));
                    assert!((s.y - a.y - dy).abs() < 1e-3, "{name}: {}", placed.name);
                }
                None => assert_eq!(
                    s, a,
                    "{name}: {} {}#{}",
                    placed.name, placed.resource, placed.placement_key
                ),
            }
        }
        assert!(moved > 0, "{name}: a settled static");
    }
}
