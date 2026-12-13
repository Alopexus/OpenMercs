//! **An open box's floor lowered: `gra1scn1`'s piers collide as they are
//! drawn** (`RULE` 131, ADR 0257; the owner on checklist 5, D5, of `RULE`
//! 123's next families: "Go on.").
//!
//! `RULE` 123 draws a boxed piece with an opening in the air when its box
//! holds 2,000 m2 of free floor (`open_boxes::OPEN_FLOOR`); `RULE` 131 lowers
//! that to `open_boxes::LOWERED_OPEN_FLOOR` and measures a roof's lift and
//! jump from the piece's highest foot (`open_boxes::highest_foot`). Here: the census of the 108
//! scenes and the 13 MercNet maps (what the lowered floor adds, with every
//! earlier box rule's switch on and off), and what a Mech, a shot and a jump
//! meet at each pier.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test open_floor -- --ignored --nocapture
//! ```

use std::collections::{BTreeSet, HashMap};

use mercs_app::open_boxes::{self, OpenBoxes, OpenFloor};
use mercs_app::sealed_boxes;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::segment_hit;

/// Updates a second.
const SECOND: usize = 182;

type Closure = Vec<(String, Vec<u8>)>;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// Each placement's `POLY` name.
fn names(bytes: &[u8], closure: &[(String, Vec<u8>)]) -> HashMap<(String, i16), String> {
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

fn every_world(bytes: &[u8]) -> Vec<(String, Closure)> {
    let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
    let mut worlds: Vec<(String, Closure)> =
        mercs_assets::mission_runtime::mission_scenes(&resources)
            .into_iter()
            .map(|scene| {
                let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
                (scene, closure)
            })
            .collect();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    for map_path in mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path)) {
        let map = mercs_assets::mwm::MercNetMap::read(&map_path).expect("the map");
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        let closure = mercs_assets::mission_runtime::closure_of(&layered, &map.scene());
        worlds.push((map.scene(), closure));
    }
    worlds
}

/// **What the lowered floor adds, in every scene and map: `gra1scn1`'s two
/// piers and nothing else**, with every earlier box rule's switch as its
/// column has it and with every one of them off at once (`RULE` 102's own
/// frame, 113's slender boxes, 120's sealed boxes: the least that leaves a
/// piece to this rule; each rule's own predicate is read whatever its
/// switch, so no piece of theirs may come here). Both presets select the
/// same pieces; under `MERCS_OPEN_BOXES=2000` (`OpenFloor::Wide`) the
/// selection is `RULE` 123's; under `boxed` none.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_lowered_open_floor_adds_the_piers_alone() {
    let bytes = archive();
    let mut added: BTreeSet<String> = BTreeSet::new();
    let mut added_off: BTreeSet<String> = BTreeSet::new();
    let mut lowered_count = 0;
    let mut wide_count = 0;
    for (scene, closure) in every_world(&bytes) {
        let assemble =
            |ruleset: Ruleset, edit: &dyn Fn(&mut mercs_app::world_repairs::AssembleOptions)| {
                let rules = FlightRules::of(ruleset);
                let mut options = mercs_session::world_repair::options(&rules);
                edit(&mut options);
                mercs_app::world::assemble_with(&bytes, &closure, options)
            };
        let keys = |w: &MissionWorld| -> BTreeSet<(String, i16)> {
            w.open_boxes
                .iter()
                .map(|&i| w.scenery_keys[i].clone())
                .collect()
        };
        let enhanced = assemble(Ruleset::ENHANCED, &|_| {});
        let classic = assemble(Ruleset::CLASSIC, &|_| {});
        let wide = assemble(Ruleset::ENHANCED, &|o| o.open_floor = OpenFloor::Wide);
        assert_eq!(keys(&enhanced), keys(&classic), "{scene}: both presets");
        let off = |o: &mut mercs_app::world_repairs::AssembleOptions| {
            o.turned_boxes = mercs_app::turned_boxes::TurnedBoxes::World;
            o.slender_boxes = mercs_app::slender_boxes::SlenderBoxes::Boxed;
            o.sealed_boxes = sealed_boxes::SealedBoxes::Boxed;
        };
        let off_lowered = assemble(Ruleset::ENHANCED, &off);
        let off_wide = assemble(Ruleset::ENHANCED, &|o| {
            off(o);
            o.open_floor = OpenFloor::Wide;
        });
        let boxed = assemble(Ruleset::ENHANCED, &|o| o.open_boxes = OpenBoxes::Boxed);
        assert!(boxed.open_boxes.is_empty(), "{scene}: boxed selects none");
        let names = names(&bytes, &closure);
        let label = |pair: &(String, i16)| {
            format!(
                "{scene}:{}:{}:{}",
                pair.0,
                pair.1,
                names.get(pair).map_or("?", String::as_str)
            )
        };
        // Each pier measured over its box's floor and over its highest foot.
        for (pair, name) in &names {
            if !name.starts_with("S_1PIER") {
                continue;
            }
            let Some(range) = boxed.placement_faces.get(pair) else {
                continue;
            };
            let mut triangles = Vec::new();
            for face in &boxed.faces[range.clone()] {
                let c = &face.positions[..face.corners];
                let v = |p: &mercs_render::math::Vec3| Vector3 {
                    x: p.x,
                    y: p.y,
                    z: p.z,
                };
                for i in 1..c.len().saturating_sub(1) {
                    triangles.push([v(&c[0]), v(&c[i]), v(&c[i + 1])]);
                }
            }
            let Some(seal) = sealed_boxes::seal_measured(&triangles) else {
                continue;
            };
            let form = sealed_boxes::open_form(&triangles, &seal);
            let floor =
                sealed_boxes::overhead(&triangles, &form.faces, &form.support).expect("drawn");
            let foot = open_boxes::highest_foot(&triangles, &seal, floor.least_clear);
            let over =
                sealed_boxes::overhead_from(&triangles, &form.faces, &form.support, Some(foot))
                    .expect("drawn");
            println!(
                "{}: free floor {:.0} m2; over its box's floor {:.2} m lift {:.0} m2 jump {:.0} m2; over its highest foot {:.2} m lift {:.0} m2 jump {:.0} m2; selected at 2,000 {}, lowered {}",
                label(pair),
                seal.free_floor,
                seal.min.y / 100.0,
                floor.lift_floor,
                floor.jump_floor,
                foot / 100.0,
                over.lift_floor,
                over.jump_floor,
                open_boxes::select_at(&triangles, OpenFloor::Wide).is_some(),
                open_boxes::select_at(&triangles, OpenFloor::Lowered).is_some()
            );
        }
        let (l, w) = (keys(&enhanced), keys(&wide));
        assert!(w.is_subset(&l), "{scene}: the lowered floor keeps 123's");
        lowered_count += l.len();
        wide_count += w.len();
        added.extend(l.difference(&w).map(&label));
        let (ol, ow) = (keys(&off_lowered), keys(&off_wide));
        assert!(ow.is_subset(&ol), "{scene}: switches off");
        added_off.extend(ol.difference(&ow).map(&label));
        // The earlier rules' selections are as they were.
        let same = |a: &[usize], aw: &MissionWorld, b: &[usize], bw: &MissionWorld| {
            a.iter()
                .map(|&i| aw.scenery_keys[i].clone())
                .collect::<Vec<_>>()
                == b.iter()
                    .map(|&i| bw.scenery_keys[i].clone())
                    .collect::<Vec<_>>()
        };
        assert!(
            same(
                &enhanced.slender_boxes,
                &enhanced,
                &wide.slender_boxes,
                &wide
            ) && same(&enhanced.sealed_boxes, &enhanced, &wide.sealed_boxes, &wide),
            "{scene}: RULE 113's and 120's as they were"
        );
    }
    println!("open boxes selected: {wide_count} at 2,000 m2, {lowered_count} lowered");
    println!("the lowered floor adds ({}): {added:?}", added.len());
    println!(
        "with every earlier box rule off, it adds ({}): {added_off:?}",
        added_off.len()
    );
    // `S_1PIERA` holds 1,490 m2 but stands on the shore's slope: measured
    // from its highest foot, a Mech walking under its land end is lifted
    // onto its deck, and it is left boxed (`RULE` 123's lift class).
    let expected: BTreeSet<String> = ["gra1scn1:GRA1ARE1:4:S_1PIERB"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(added, expected, "the pier alone");
    assert_eq!(
        added_off, expected,
        "the pier alone, every earlier switch off"
    );
}

/// Both builds' box round a pier: Enhanced's rules but for `RULE` 131's
/// column, `RULE` 123's floor (a Custom ruleset, the control).
fn wide() -> Ruleset {
    Ruleset {
        rules: Rules {
            open_floor: mercs_campaign::ruleset::OpenFloor::Wide,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// `gra1scn1` as a flight under `ruleset` starts it, the player in
/// `chassis`, powered up, collision damage off: the runtime, its world and
/// the scenery index of `poly`.
fn mission(
    bytes: &[u8],
    ruleset: Ruleset,
    chassis: &str,
    poly: &str,
) -> (MissionRuntime, MissionWorld, usize) {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec!["gra1scn1".to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("the scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &Some(chassis.to_owned()),
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    runtime.match_options.collision_damage = false;
    runtime.pilots[0].mech.power.state = mercs_sim::movement::power::RUNNING;
    let names = names(bytes, &closure);
    let index = (0..world.scenery_keys.len())
        .find(|&i| names.get(&world.scenery_keys[i]).is_some_and(|n| n == poly))
        .unwrap_or_else(|| panic!("gra1scn1 has a {poly}"));
    (runtime, world, index)
}

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

/// Pilot 0 put at `at`, standing still, heading `heading` degrees.
fn place(runtime: &mut MissionRuntime, at: Vector3, heading: f32) {
    {
        let pilot = &mut runtime.pilots[0];
        pilot.mech.position = at;
        pilot.mech.integrated_position = at;
        pilot.mech.heading_degrees = heading;
        pilot.mech.motion_x.velocity = 0.0;
        pilot.mech.motion_y.velocity = 0.0;
        pilot.mech.motion_z.velocity = 0.0;
        pilot.previous_position = at;
    }
    let index = runtime.pilots[0].actor_index.expect("a placed pilot");
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(Some(handle)) = runtime.actor_handles.get(index).copied() {
        runtime.world.set_position(handle, at);
    }
}

/// The ground under `(x, z)`: the highest surface under `below`.
fn ground(runtime: &MissionRuntime, x: f32, z: f32, below: f32) -> f32 {
    runtime.support.height_below(x, z, below)
}

/// What a walk did: the farthest it came along its axis, its world
/// collisions within 15 m of the deck, how far it was ever stood over the ground under the deck, how
/// far it was pushed off its line, where it ended.
struct Walk {
    farthest: f32,
    collisions: u64,
    lifted: f32,
    drift: f32,
    end: Vector3,
}

/// Pilot 0 walked from `start` at full throttle along `x` (`along_x`) or `z`,
/// forwards (`+`) or back, for `seconds`; `lifted` measured against the ground
/// under `under` (the deck's underside) inside `inside`.
#[allow(clippy::too_many_arguments)]
fn walk(
    runtime: &mut MissionRuntime,
    start: Vector3,
    along_x: bool,
    forwards: bool,
    seconds: usize,
    under: f32,
    inside: (Vector3, Vector3),
) -> Walk {
    let heading = match (along_x, forwards) {
        (true, true) => 90.0,
        (true, false) => 270.0,
        (false, true) => 0.0,
        (false, false) => 180.0,
    };
    place(runtime, start, heading);
    let input = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let axis = |p: Vector3| if along_x { p.x } else { p.z };
    let off = |p: Vector3| if along_x { p.z } else { p.x };
    let mut out = Walk {
        farthest: axis(start),
        collisions: 0,
        lifted: 0.0,
        drift: 0.0,
        end: start,
    };
    for tick in 0..seconds * SECOND {
        let collided = runtime.step(&input).world_collisions;
        let p = runtime.pilots[0].mech.position;
        // World collisions within 15 m of the deck's plan (the ground
        // beyond is not the measure).
        if p.x > inside.0.x - 1_500.0
            && p.x < inside.1.x + 1_500.0
            && p.z > inside.0.z - 1_500.0
            && p.z < inside.1.z + 1_500.0
        {
            out.collisions += collided;
        }
        // The first ticks after a placement may still read the walk before
        // (the same runtime walks both ways).
        if tick < 10 {
            continue;
        }
        out.drift = out.drift.max((off(p) - off(start)).abs());
        out.farthest = if forwards {
            out.farthest.max(axis(p))
        } else {
            out.farthest.min(axis(p))
        };
        if p.x > inside.0.x && p.x < inside.1.x && p.z > inside.0.z && p.z < inside.1.z {
            out.lifted = out
                .lifted
                .max(p.y - ground(runtime, p.x, p.z, under - 50.0));
        }
        out.end = p;
    }
    out
}

/// **What a Mech, a shot and a jump meet at each pier** (`S_1PIERA`, its
/// piles standing on the shore's slope, left boxed by the lowered rule's
/// measure; `S_1PIERB`, drawn), under `RULE` 123's floor (the box, a Custom
/// ruleset), Enhanced and Classic, each walk from a fresh start:
///
/// 1. **Under the deck**: the Catapult, the Atlas and the Mauler walk across
///    under `S_1PIERB` between two pairs of piles, both ways, through, with
///    no world collision within 15 m of it, never stood over the ground,
///    never pushed aside (the box stopped them, under Enhanced's rules);
///    walking along under it from its sea end towards the shore, none is
///    ever stood over the ground under the deck.
/// 2. **On the deck**: let down onto it, a Mech rests on its top; walking
///    along it to its sea end it stays on the top, then walks off the end and
///    comes down to the ground.
/// 3. **Shots**: 3 m over the ground across under the deck it passes (the
///    box stopped it); at a pile it stops.
/// 4. **A jump from under**: the Catapult holds its jets 3 s under the deck
///    at each pile pair's middle and comes down under it, never stood on the
///    deck (the ground and the clear height printed).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
#[allow(clippy::too_many_lines)]
fn what_a_mech_a_shot_and_a_jump_meet_at_the_piers() {
    let bytes = archive();
    let jumper = std::env::var("MERCS_PIER_JUMPER").unwrap_or_else(|_| "catapult".to_owned());
    for poly in ["S_1PIERA", "S_1PIERB"] {
        for (label, ruleset) in [
            ("Wide", wide()),
            ("Enhanced", Ruleset::ENHANCED),
            ("Classic", Ruleset::CLASSIC),
        ] {
            let drawn_rule = label != "Wide" && poly == "S_1PIERB";
            let (runtime, world, index) = mission(&bytes, ruleset, "catapult", poly);
            let target = runtime.scenery[index];
            assert_eq!(target.polygons.is_some(), drawn_rule, "{poly} {label}");
            assert_eq!(world.open_boxes.contains(&index), drawn_rule);
            let pair = &world.scenery_keys[index];
            let range = world.placement_faces.get(pair).expect("drawn").clone();
            let mut triangles = Vec::new();
            for face in &world.faces[range] {
                let c = &face.positions[..face.corners];
                for i in 1..c.len().saturating_sub(1) {
                    let v = |p: &mercs_render::math::Vec3| point(p.x, p.y, p.z);
                    triangles.push([v(&c[0]), v(&c[i]), v(&c[i + 1])]);
                }
            }
            let seal = sealed_boxes::seal_measured(&triangles).expect("drawn");
            let mut shells: Vec<(Vector3, Vector3)> = seal
                .shells
                .iter()
                .map(|shell| {
                    let mut lo = point(f32::MAX, f32::MAX, f32::MAX);
                    let mut hi = point(f32::MIN, f32::MIN, f32::MIN);
                    for &t in &shell.triangles {
                        for c in triangles[t] {
                            lo = point(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z));
                            hi = point(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z));
                        }
                    }
                    (lo, hi)
                })
                .collect();
            shells.sort_by(|a, b| (b.1.x - b.0.x).total_cmp(&(a.1.x - a.0.x)));
            let deck = shells[0];
            let piles = &shells[1..];
            let (under, top) = (deck.0.y, deck.1.y);
            let mid_x = (deck.0.x + deck.1.x) / 2.0;
            // The pile pairs along z, and the middles between them.
            let mut rows: Vec<f32> = piles.iter().map(|(lo, hi)| (lo.z + hi.z) / 2.0).collect();
            rows.sort_by(f32::total_cmp);
            rows.dedup_by(|a, b| (*a - *b).abs() < 100.0);
            let gaps: Vec<f32> = rows.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
            println!(
                "{poly} {label}: deck x {:.2}..{:.2} z {:.2}..{:.2}, underside {:.2} top {:.2} m; pile rows at z {:?} m",
                deck.0.x / 100.0,
                deck.1.x / 100.0,
                deck.0.z / 100.0,
                deck.1.z / 100.0,
                under / 100.0,
                top / 100.0,
                rows.iter()
                    .map(|z| (z / 10.0).round() / 10.0)
                    .collect::<Vec<_>>()
            );
            // The ground under the deck along its middle, every 5 m.
            let mut z = deck.0.z;
            let mut profile = Vec::new();
            while z <= deck.1.z {
                profile.push((z, ground(&runtime, mid_x, z, under - 50.0)));
                z += 500.0;
            }
            println!(
                "{poly} {label}: the ground under the deck's middle (z, ground, clear under the underside, top over the ground) m: {:?}",
                profile
                    .iter()
                    .map(|(z, g)| (
                        (z / 10.0).round() / 10.0,
                        (g / 10.0).round() / 10.0,
                        ((under - g) / 10.0).round() / 10.0,
                        ((top - g) / 10.0).round() / 10.0
                    ))
                    .collect::<Vec<_>>()
            );
            let inside = (deck.0, deck.1);
            // 1: across under the deck, between the two pile pairs where the
            // ground stands lowest (the most clear).
            let across_z = *gaps
                .iter()
                .min_by(|a, b| {
                    ground(&runtime, mid_x, **a, under - 50.0).total_cmp(&ground(
                        &runtime,
                        mid_x,
                        **b,
                        under - 50.0,
                    ))
                })
                .expect("a gap");
            let (west, east) = (deck.0.x - 1_500.0, deck.1.x + 1_500.0);
            for chassis in ["catapult", "atlas", "mauler"] {
                for east_bound in [true, false] {
                    let (mut runtime, _, _) = mission(&bytes, ruleset, chassis, poly);
                    let from = if east_bound { west } else { east };
                    let start = point(
                        from,
                        ground(&runtime, from, across_z, under - 50.0),
                        across_z,
                    );
                    let w = walk(&mut runtime, start, true, east_bound, 12, under, inside);
                    let through = if east_bound {
                        w.farthest > deck.1.x + 500.0
                    } else {
                        w.farthest < deck.0.x - 500.0
                    };
                    println!(
                        "{poly} {label} {chassis} across {}: at z {:.2} m from x {:.2}: farthest x {:.2} m, ends at ({:.2}, {:.2}), {} world collisions, stood at most {:.2} m over the ground under the deck, pushed aside {:.2} m, through {through}",
                        if east_bound { "east" } else { "west" },
                        across_z / 100.0,
                        start.x / 100.0,
                        w.farthest / 100.0,
                        w.end.x / 100.0,
                        w.end.y / 100.0,
                        w.collisions,
                        w.lifted / 100.0,
                        w.drift / 100.0
                    );
                    if drawn_rule {
                        assert!(through, "{poly} {label} {chassis}: walks under the deck");
                        assert_eq!(w.collisions, 0, "{poly} {label} {chassis}");
                        assert!(w.lifted <= 100.0, "{poly} {label} {chassis}: lifted");
                        assert!(w.drift <= 100.0, "{poly} {label} {chassis}: pushed aside");
                    } else if label != "Classic" {
                        // (Classic's player sweep is not the measure here:
                        // its walk at a box is the original's, either rule.)
                        assert!(!through, "{poly} {label} {chassis}: the box stops it");
                    }
                }
                let (mut runtime, _, _) = mission(&bytes, ruleset, chassis, poly);
                // Along under the deck from its sea end (the lower ground)
                // towards the other: never lifted.
                let (lo_end, hi_end) = (profile[1], profile[profile.len() - 2]);
                let sea_first = lo_end.1 <= hi_end.1;
                let from_z = if sea_first {
                    deck.0.z - 1_500.0
                } else {
                    deck.1.z + 1_500.0
                };
                let start = point(mid_x, ground(&runtime, mid_x, from_z, under - 50.0), from_z);
                let w = walk(&mut runtime, start, false, sea_first, 20, under, inside);
                println!(
                    "{poly} {label} {chassis} along under from the {} end: farthest z {:.2} m (deck z {:.2}..{:.2}), {} world collisions, stood at most {:.2} m over the ground under the deck, ends at y {:.2} m",
                    if sea_first { "south" } else { "north" },
                    w.farthest / 100.0,
                    deck.0.z / 100.0,
                    deck.1.z / 100.0,
                    w.collisions,
                    w.lifted / 100.0,
                    w.end.y / 100.0
                );
                if drawn_rule {
                    assert!(
                        w.lifted <= 100.0,
                        "{poly} {label} {chassis}: lifted under the deck"
                    );
                }
            }
            let (mut runtime, _, _) = mission(&bytes, ruleset, "catapult", poly);
            // 2: let down onto the deck near its land end, walk along it and
            // off the sea end.
            let (lo_end, hi_end) = (profile[1], profile[profile.len() - 2]);
            let sea_south = lo_end.1 <= hi_end.1;
            let land_z = if sea_south {
                deck.1.z - 500.0
            } else {
                deck.0.z + 500.0
            };
            place(&mut runtime, point(mid_x, top + 300.0, land_z), 0.0);
            runtime.pilots[0].mech.supported = false;
            for _ in 0..3 * SECOND {
                let _ = runtime.step(&MechInput::default());
            }
            let rest = runtime.pilots[0].mech.position.y;
            println!(
                "{poly} {label}: let down 3 m over the deck ({:.2} m): rests at {:.2} m",
                top / 100.0,
                rest / 100.0
            );
            assert!(
                (rest - top).abs() <= 50.0,
                "{poly} {label}: rests on the deck"
            );
            let start = runtime.pilots[0].mech.position;
            let input = MechInput {
                throttle: 1.0,
                ..MechInput::default()
            };
            place(&mut runtime, start, if sea_south { 180.0 } else { 0.0 });
            let mut least_on = f32::MAX;
            let mut off_end = None;
            for tick in 0..30 * SECOND {
                let _ = runtime.step(&input);
                let p = runtime.pilots[0].mech.position;
                let on = p.z > deck.0.z && p.z < deck.1.z;
                if on && (p.z - land_z).abs() > 500.0 {
                    least_on = least_on.min(p.y);
                }
                if !on && off_end.is_none() {
                    off_end = Some(tick);
                }
            }
            let end = runtime.pilots[0].mech.position;
            let below = ground(&runtime, end.x, end.z, end.y + 100.0);
            println!(
                "{poly} {label}: walks along the deck: lowest on it {:.2} m, off its end after {:.1} s, ends at ({:.2}, {:.2}, {:.2}) m, the ground there {:.2} m",
                least_on / 100.0,
                off_end.map_or(-1.0, |t| t as f32 / SECOND as f32),
                end.x / 100.0,
                end.y / 100.0,
                end.z / 100.0,
                below / 100.0
            );
            assert!(least_on >= top - 50.0, "{poly} {label}: stays on the deck");
            assert!(off_end.is_some(), "{poly} {label}: walks off the end");
            assert!(end.y < under, "{poly} {label}: comes down off the end");
            // 3: shots.
            let ga = ground(&runtime, mid_x, across_z, under - 50.0);
            let across = segment_hit(
                point(west, ga + 300.0, across_z),
                point(east, ga + 300.0, across_z),
                &target,
                &runtime.scenery_polygons,
            );
            let pile = piles[0];
            let (px, pz) = ((pile.0.x + pile.1.x) / 2.0, (pile.0.z + pile.1.z) / 2.0);
            let py = pile.0.y + 300.0;
            let from_x = if px < mid_x { west } else { east };
            let at_pile = segment_hit(
                point(from_x, py, pz),
                point(px, py, pz),
                &target,
                &runtime.scenery_polygons,
            );
            let show = |h: Option<mercs_sim::projectiles::SegmentHit>| {
                h.map_or_else(
                    || "passes".to_owned(),
                    |h| format!("stops after {:.2} m", h.distance / 100.0),
                )
            };
            println!(
                "{poly} {label}: a shot 3 m up across under the deck: {}; at a pile: {}",
                show(across),
                show(at_pile)
            );
            if drawn_rule {
                assert!(across.is_none(), "{poly} {label}: under the deck");
            } else {
                assert!(across.is_some(), "{poly} {label}: the box stops it");
            }
            assert!(at_pile.is_some(), "{poly} {label}: the pile stops it");
            // 4: a jump from under at each gap's middle, the jump held 3 s,
            // each from a fresh start.
            let mut on_deck = Vec::new();
            for &gz in &gaps {
                let (mut runtime, _, _) = mission(&bytes, ruleset, &jumper, poly);
                assert!(
                    runtime.pilots[0].mech.jump_capable(),
                    "{jumper} has jump jets"
                );
                let g = ground(&runtime, mid_x, gz, under - 50.0);
                place(&mut runtime, point(mid_x, g + 10.0, gz), 0.0);
                for _ in 0..SECOND {
                    let _ = runtime.step(&MechInput::default());
                }
                let start = runtime.pilots[0].mech.position.y;
                let mut peak = f32::MIN;
                let mut stood_over = false;
                for tick in 0..10 * SECOND {
                    let input = MechInput {
                        jump: tick < 3 * SECOND,
                        ..MechInput::default()
                    };
                    let _ = runtime.step(&input);
                    let m = &runtime.pilots[0].mech;
                    peak = peak.max(m.position.y);
                    stood_over |= m.supported && m.position.y >= under;
                }
                let end = runtime.pilots[0].mech.position.y;
                let stood_on_deck = stood_over || (end - top).abs() <= 100.0;
                println!(
                    "{poly} {label}: a jump from under at z {:.2} m (ground {:.2}, underside {:.2} m over it; stands at {:.2}): peak {:.2} m over the ground, ends at {:.2} m ({})",
                    gz / 100.0,
                    g / 100.0,
                    (under - g) / 100.0,
                    start / 100.0,
                    (peak - g) / 100.0,
                    end / 100.0,
                    if stood_on_deck {
                        "ON THE DECK"
                    } else {
                        "under"
                    }
                );
                if stood_on_deck {
                    on_deck.push(gz);
                }
            }
            if drawn_rule {
                assert!(
                    on_deck.is_empty(),
                    "{poly} {label}: a jump from under stands on the deck at z {on_deck:?}"
                );
            }
        }
    }
}
