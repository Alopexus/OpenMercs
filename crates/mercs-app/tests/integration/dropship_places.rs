#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Where each DropShip is drawn, where it collides and where the ground
//! is held flat for it** (an instrument; the owner's checklist 25 note:
//! "that dropship appears to be offset quite substantially from where it
//! should be sitting on the map [...] I can see a flat patch of ground
//! nearby that I think it is supposed to be sitting on top of [...] the
//! geometry of the dc dropship is offset substantially from where it's
//! 'target lock' reticle resides").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_SCENES=out3scn1,out4scn1 \
//!   cargo test -p mercs-app --release --test integration dropship_places:: -- --ignored --nocapture
//! ```
//!
//! For every static object whose model's `POLY` name holds `DROP` (or the
//! names `MERCS_POLY` lists), in each scene of `MERCS_SCENES` (default
//! `out3scn1,out4scn1`; `all` for every mission scene): its placement's
//! origin, its drawn box (centre and size, world), each collider that
//! stands for it (box and sphere), its destroyed form, whether a path task
//! moves it, what the world's repairs did to it, and the relief under each
//! of those points on Enhanced's ground.

use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::StandIns;
use mercs_terrain::{Features, Recipe};

use crate::common::{archive, stand_ins};
use crate::vehicle_alignment::poly_names;

fn scenes(bytes: &[u8]) -> Vec<String> {
    let named = std::env::var("MERCS_SCENES").unwrap_or_else(|_| "out3scn1,out4scn1".to_owned());
    if named.trim() == "all" {
        let resources = assembly::bwd_resources(bytes);
        let mut all: Vec<String> = resources
            .keys()
            .map(|name| name.to_ascii_lowercase())
            .filter(|name| name.len() == 8 && &name[4..7] == "scn")
            .collect();
        all.sort();
        all.dedup();
        return all;
    }
    named.split(',').map(|s| s.trim().to_owned()).collect()
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; an instrument"]
#[allow(clippy::too_many_lines)]
fn where_each_dropship_stands() {
    let bytes = archive();
    let wanted: Vec<String> = std::env::var("MERCS_POLY")
        .map(|v| {
            v.split(',')
                .map(|s| s.trim().to_ascii_uppercase())
                .collect()
        })
        .unwrap_or_else(|_| vec!["DROP".to_owned()]);
    for scene in scenes(&bytes) {
        let resources = assembly::bwd_resources(&bytes);
        let closure = assembly::closure_of(&resources, &scene);
        if closure.is_empty() {
            println!("{scene}: resolved to nothing");
            continue;
        }
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let ins = StandIns {
            ground_relief: true,
            ..stand_ins()
        };
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, ins)
        else {
            println!("{scene}: does not assemble");
            continue;
        };
        let models = measure_actors(&bytes, &mut runtime, &report);
        // Every chassis whose root (node 1) is authored off the chassis's
        // own origin in plan, MERCS_ROOTS_OFF units or more.
        if let Some(least) = std::env::var("MERCS_ROOTS_OFF")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
        {
            let mut names: Vec<&String> = models.keys().collect();
            names.sort();
            for name in names {
                let model = &models[name];
                let Some(root) = model.node_origin(model.node_namespace_base + 1) else {
                    continue;
                };
                if root[0].hypot(root[2]) >= least {
                    println!(
                        "    root off: {scene} {name}: node 1 at ({:.1}, {:.1}, {:.1}), {:.1} off in plan; {} parts",
                        root[0],
                        root[1],
                        root[2],
                        root[0].hypot(root[2]),
                        model.part_nodes.len(),
                    );
                }
            }
        }
        if let Some(model) = models
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("turrete"))
            .map(|(_, m)| m)
        {
            println!("
{scene}: turrete's nodes (key less the namespace base {}, parent, origin in the chassis's frame, triangles):", model.node_namespace_base);
            let mut keys: Vec<i32> = model.node_origins.keys().copied().collect();
            keys.sort_unstable();
            for key in keys {
                let part = model.part_nodes.iter().find(|p| p.node_key == key);
                let o = model.node_origins[&key];
                println!(
                    "    node {:>3} parent {:?} at ({:.0}, {:.0}, {:.0}) triangles {}",
                    key - model.node_namespace_base,
                    part.and_then(|p| p.parent_key)
                        .map(|k| k - model.node_namespace_base),
                    o[0],
                    o[1],
                    o[2],
                    part.map_or(0, |p| p.triangles.len()),
                );
            }
            println!("    thing nodes {:?}", model.thing_nodes);
        }
        let built = world::assemble(&bytes, &closure);
        built.install(&mut runtime, &report.statics);
        let names = closure.iter().map(|(name, _)| name.as_str());
        let relief_on = mercs_app::relief_install::install_sharing_shaped(
            &built,
            &mut runtime,
            &scene,
            names,
            20.0,
            Recipe::CURRENT,
            Features::DEFAULT,
        )
        .is_ok();
        let relief = |x: f64, z: f64| -> f32 {
            #[allow(clippy::cast_possible_truncation)]
            runtime
                .support
                .relief()
                .and_then(|field| field.height_at(x as f32, z as f32))
                .unwrap_or(0.0)
        };
        let polys = poly_names(&bytes, &closure);
        println!(
            "
{scene}: {} statics, {} actors; path tasks on {:?}; actor chassis {:?}",
            report.statics.len(),
            runtime.actors.len(),
            built
                .path_tasks
                .iter()
                .map(|t| format!(
                    "{}#{} {}",
                    t.resource,
                    t.key,
                    polys
                        .get(&(t.resource.to_ascii_uppercase(), t.key))
                        .cloned()
                        .unwrap_or_default()
                ))
                .collect::<Vec<_>>(),
            report.actor_chassis,
        );
        // Every actor, and every placement of a wanted model, a static or not.
        let least: f32 = std::env::var("MERCS_ACTORS_OFF")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0.0);
        for (index, actor) in runtime.actors.iter().enumerate() {
            let off = runtime
                .actor_volumes
                .get(index)
                .copied()
                .flatten()
                .map_or(0.0, |v| v.centre.x.hypot(v.centre.z));
            if off < least {
                continue;
            }
            println!(
                "    actor {index} {}: placed at ({:.0}, {:.0}, {:.0}) heading {:.0}, the relief there {:.0}",
                report.actor_chassis.get(index).cloned().unwrap_or_default(),
                actor.x,
                actor.y,
                actor.z,
                actor.heading_degrees,
                relief(f64::from(actor.x), f64::from(actor.z)),
            );
            if let Some(Some(v)) = runtime.actor_volumes.get(index) {
                println!(
                    "        its volume: centre ({:.0}, {:.0}, {:.0}) off its origin in its own frame, half extents ({:.0}, {:.0}, {:.0}), sphere centre ({:.0}, {:.0}, {:.0}) r {:.0}",
                    v.centre.x,
                    v.centre.y,
                    v.centre.z,
                    v.half_extents.x,
                    v.half_extents.y,
                    v.half_extents.z,
                    v.sphere_centre.x,
                    v.sphere_centre.y,
                    v.sphere_centre.z,
                    v.sphere_radius,
                );
                let t = v.in_world(
                    0,
                    mercs_sim::movement::Vector3 {
                        x: actor.x,
                        y: actor.y,
                        z: actor.z,
                    },
                    actor.heading_degrees,
                    0.0,
                );
                let top = |x: f32, z: f32| runtime.support.height_below(x, z, 1.0e7);
                let (cx, cz) = ((t.min.x + t.max.x) * 0.5, (t.min.z + t.max.z) * 0.5);
                println!(
                    "        in the world: x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}, its centre ({cx:.0}, {cz:.0}) {:.0} from its origin in plan",
                    t.min.x,
                    t.max.x,
                    t.min.y,
                    t.max.y,
                    t.min.z,
                    t.max.z,
                    (cx - actor.x).hypot(cz - actor.z),
                );
                println!(
                    "        the ground (relief / highest surface): at its origin {:.0} / {:.0}; under its centre {:.0} / {:.0}; at its box's corners {:.0} / {:.0}, {:.0} / {:.0}, {:.0} / {:.0}, {:.0} / {:.0}",
                    relief(f64::from(actor.x), f64::from(actor.z)),
                    top(actor.x, actor.z),
                    relief(f64::from(cx), f64::from(cz)),
                    top(cx, cz),
                    relief(f64::from(t.min.x), f64::from(t.min.z)),
                    top(t.min.x, t.min.z),
                    relief(f64::from(t.min.x), f64::from(t.max.z)),
                    top(t.min.x, t.max.z),
                    relief(f64::from(t.max.x), f64::from(t.min.z)),
                    top(t.max.x, t.min.z),
                    relief(f64::from(t.max.x), f64::from(t.max.z)),
                    top(t.max.x, t.max.z),
                );
                // **Which of the two places the scene was authored round**: at the
                // origin and at the authored centre, the highest surface on a 5 m
                // grid over the hull's own square, the nearest markers, and every
                // other actor's spawn and static object within 150 m.
                let half = v.half_extents.x.max(v.half_extents.z);
                for (what, x0, z0) in [
                    ("its origin", actor.x, actor.z),
                    ("its authored centre", cx, cz),
                ] {
                    let (mut low, mut high, mut over) = (f32::MAX, f32::MIN, 0);
                    let n = (half / 500.0).ceil() as i32;
                    let mut samples = 0;
                    for i in -n..=n {
                        for j in -n..=n {
                            let h = top(x0 + i as f32 * 500.0, z0 + j as f32 * 500.0);
                            low = low.min(h);
                            high = high.max(h);
                            over += usize::from(h.abs() > 1.0);
                            samples += 1;
                        }
                    }
                    println!(
                        "        at {what} ({x0:.0}, {z0:.0}): the highest surface under the hull's square {low:.0} to {high:.0}, {over} of {samples} samples off the floor plane"
                    );
                    let mut markers: Vec<(f32, usize, &mercs_sim::world::MarkerObject)> = runtime
                        .world
                        .markers
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| m.in_use)
                        .map(|(k, m)| ((m.position.x - x0).hypot(m.position.z - z0), k, m))
                        .collect();
                    markers.sort_by(|a, b| a.0.total_cmp(&b.0));
                    for (d, k, m) in markers.iter().take(3) {
                        println!(
                            "            marker {k} at ({:.0}, {:.0}, {:.0}) radius {:.0} group {}: {d:.0} away",
                            m.position.x, m.position.y, m.position.z, m.radius, m.owning_group
                        );
                    }
                    for (other, placed) in runtime.actors.iter().enumerate() {
                        let d = (placed.x - x0).hypot(placed.z - z0);
                        if other != index && d < 15_000.0 {
                            println!(
                                "            actor {other} {} spawns {d:.0} away",
                                report.actor_chassis.get(other).cloned().unwrap_or_default()
                            );
                        }
                    }
                    for (k, t) in built.scenery.iter().enumerate() {
                        let (tx, tz) = ((t.min.x + t.max.x) * 0.5, (t.min.z + t.max.z) * 0.5);
                        let d = (tx - x0).hypot(tz - z0);
                        let reach = (t.max.x - t.min.x).hypot(t.max.z - t.min.z) * 0.5;
                        if d - reach < half * 1.5 {
                            println!(
                                "            scenery {k} {:?} category {}: centre {d:.0} away, x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}",
                                built.scenery_keys.get(k),
                                built.scenery_categories.get(k).copied().unwrap_or(255),
                                t.min.x,
                                t.max.x,
                                t.min.y,
                                t.max.y,
                                t.min.z,
                                t.max.z
                            );
                        }
                    }
                }
                // The ground round the origin and round the centre, every 5 m out to 40 m, east.
                for (what, x0, z0) in [("origin", actor.x, actor.z), ("centre", cx, cz)] {
                    let line: Vec<String> = (0..=8)
                        .map(|k| {
                            format!(
                                "{:.0}",
                                relief(f64::from(x0 + 500.0 * k as f32), f64::from(z0))
                            )
                        })
                        .collect();
                    println!(
                        "        the relief east of its {what}, every 5 m: {}",
                        line.join(" ")
                    );
                }
            }
        }
        let mut placements: Vec<(&(String, i16), &String)> = polys
            .iter()
            .filter(|(_, poly)| wanted.iter().any(|w| poly.to_ascii_uppercase().contains(w)))
            .collect();
        placements.sort();
        for (pair, poly) in placements {
            let Some(range) = built.placement_faces.get(pair).cloned() else {
                println!("    placement {} #{} {poly}: no faces", pair.0, pair.1);
                continue;
            };
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for face in &built.faces[range] {
                for corner in &face.positions[..face.corners] {
                    for (a, v) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                        lo[a] = lo[a].min(v);
                        hi[a] = hi[a].max(v);
                    }
                }
            }
            let origin = built
                .placement_frames
                .get(pair)
                .map(|f| [f.rows[0][3], f.rows[1][3], f.rows[2][3]]);
            println!(
                "    placement {} #{} {poly}: origin {:?}; drawn x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}; colliders {}; a static {}; the relief under its centre {:.0}, corners {:.0} {:.0} {:.0} {:.0}",
                pair.0,
                pair.1,
                origin.map(|o| o.map(|v| v.round())),
                lo[0],
                hi[0],
                lo[1],
                hi[1],
                lo[2],
                hi[2],
                built.scenery_keys.iter().filter(|k| *k == pair).count(),
                report
                    .statics
                    .iter()
                    .any(|s| s.resource == pair.0 && s.placement_key == pair.1),
                relief(
                    f64::from(lo[0] + hi[0]) * 0.5,
                    f64::from(lo[2] + hi[2]) * 0.5
                ),
                relief(f64::from(lo[0]), f64::from(lo[2])),
                relief(f64::from(lo[0]), f64::from(hi[2])),
                relief(f64::from(hi[0]), f64::from(lo[2])),
                relief(f64::from(hi[0]), f64::from(hi[2])),
            );
        }
        for placed in &report.statics {
            let pair = (placed.resource.clone(), placed.placement_key);
            let poly = polys.get(&pair).cloned().unwrap_or_default();
            let named = placed.name.to_ascii_uppercase();
            if !wanted
                .iter()
                .any(|w| poly.to_ascii_uppercase().contains(w) || named.contains(w))
            {
                continue;
            }
            println!(
                "\n{scene} {} #{} {poly} \"{}\" hit points {} destroyed form #{} (relief {})",
                placed.resource,
                placed.placement_key,
                placed.name,
                placed.hit_points,
                placed.destroyed_placement_key,
                if relief_on { "on" } else { "none" }
            );
            let Some(frame) = built.placement_frames.get(&pair) else {
                println!("    no frame");
                continue;
            };
            let origin = [frame.rows[0][3], frame.rows[1][3], frame.rows[2][3]];
            println!(
                "    origin ({:.0}, {:.0}, {:.0}), the relief there {:.0}; parent {:?}; a path task moves it: {}",
                origin[0],
                origin[1],
                origin[2],
                relief(origin[0], origin[2]),
                built.placement_parents.get(&pair),
                built
                    .path_tasks
                    .iter()
                    .any(|t| t.resource.eq_ignore_ascii_case(&pair.0)
                        && (t.key == pair.1 || t.subtree.contains(&pair.1))),
            );
            // The drawn box, world axes.
            let draw = |what: &str, of: &(String, i16)| {
                let Some(range) = built.placement_faces.get(of).cloned() else {
                    println!("    {what} #{}: no faces", of.1);
                    return;
                };
                let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
                for face in &built.faces[range.clone()] {
                    for corner in &face.positions[..face.corners] {
                        let p = [corner.x, corner.y, corner.z].map(f64::from);
                        for a in 0..3 {
                            lo[a] = lo[a].min(p[a]);
                            hi[a] = hi[a].max(p[a]);
                        }
                    }
                }
                if lo[0] > hi[0] {
                    println!(
                        "    {what} #{}: {} faces, none with corners",
                        of.1,
                        range.len()
                    );
                    return;
                }
                let c = [0, 1, 2].map(|a| (lo[a] + hi[a]) * 0.5);
                println!(
                    "    {what} #{} {}: drawn box centre ({:.0}, {:.0}, {:.0}), {:.0} off the origin in plan; x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}; the relief under its centre {:.0}, at its corners {:.0} {:.0} {:.0} {:.0}",
                    of.1,
                    polys.get(of).cloned().unwrap_or_default(),
                    c[0],
                    c[1],
                    c[2],
                    (c[0] - origin[0]).hypot(c[2] - origin[2]),
                    lo[0],
                    hi[0],
                    lo[1],
                    hi[1],
                    lo[2],
                    hi[2],
                    relief(c[0], c[2]),
                    relief(lo[0], lo[2]),
                    relief(lo[0], hi[2]),
                    relief(hi[0], lo[2]),
                    relief(hi[0], hi[2]),
                );
            };
            draw("standing", &pair);
            // Everything authored under it, and its destroyed form's tree.
            let mut children: Vec<(String, i16)> = built
                .placement_parents
                .iter()
                .filter(|(child, parent)| {
                    child.0 == pair.0
                        && (**parent == pair.1 || **parent == placed.destroyed_placement_key)
                })
                .map(|(child, _)| child.clone())
                .collect();
            children.sort();
            if placed.destroyed_placement_key >= 0 {
                draw(
                    "destroyed form",
                    &(pair.0.clone(), placed.destroyed_placement_key),
                );
            }
            for child in &children {
                draw("child", child);
            }
            // The colliders that stand for it.
            for (index, key) in built.scenery_keys.iter().enumerate() {
                if *key != pair {
                    continue;
                }
                let t = &built.scenery[index];
                let c = [
                    f64::from(t.min.x + t.max.x) * 0.5,
                    f64::from(t.min.y + t.max.y) * 0.5,
                    f64::from(t.min.z + t.max.z) * 0.5,
                ];
                println!(
                    "    collider {index} (category {}, turned {}): box centre ({:.0}, {:.0}, {:.0}), {:.0} off the origin in plan; x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}; sphere ({:.0}, {:.0}, {:.0}) r {:.0}; the relief under its centre {:.0}",
                    built.scenery_categories.get(index).copied().unwrap_or(255),
                    built.turned_boxes.contains(&index),
                    c[0],
                    c[1],
                    c[2],
                    (c[0] - origin[0]).hypot(c[2] - origin[2]),
                    t.min.x,
                    t.max.x,
                    t.min.y,
                    t.max.y,
                    t.min.z,
                    t.max.z,
                    t.sphere_centre.x,
                    t.sphere_centre.y,
                    t.sphere_centre.z,
                    t.sphere_radius,
                    relief(c[0], c[2]),
                );
            }
            if let Some(body) = built.bodies.get(&pair) {
                println!(
                    "    body sphere ({:.0}, {:.0}, {:.0}) r {:.0}",
                    body.centre.x, body.centre.y, body.centre.z, body.radius
                );
            }
            for settled in &built.settled {
                let text = format!("{settled:?}");
                if text.to_ascii_uppercase().contains(&pair.0) {
                    println!("    settled: {text}");
                }
            }
            for realigned in &built.realigned {
                let text = format!("{realigned:?}");
                if text.to_ascii_uppercase().contains(&pair.0) {
                    println!("    realigned: {text}");
                }
            }
        }
    }
}

/// **The DropShip emplacement stands on its origin** (`RULE` 106, ADR 0213;
/// `mercs_sim::chassis_roots`). On `out3scn1` and `out4scn1`, the two scenes
/// that spawn `turrete`, measured under the rule: its volume's centre lies
/// within two metres of its origin in plan, its box stands on the floor
/// (its foot within half a metre of the actor's height), and the ground
/// under its whole square is the flat floor the scene is authored round
/// (no terrain sheet under it, the relief held flat). **The control**:
/// measured as the archive authors it, the volume's centre stands 92.9 m
/// off (the fault this pins). Every other actor's volume is the same under
/// both, to the bit; and `timbrwlf`, a chassis the rule does not name, is
/// the same model under both.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_dropship_emplacement_stands_on_its_origin() {
    use mercs_assets::chassis_model::{self, RootPlace};
    use mercs_sim::chassis_roots::ChassisRoots;
    let bytes = archive();
    let measured = |scene: &str, roots: ChassisRoots| {
        let resources = assembly::bwd_resources(&bytes);
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let ins = StandIns {
            ground_relief: true,
            ..stand_ins()
        };
        let (mut runtime, report) = assembly::assemble(&bytes, &closure, &groups, &catalog, ins)
            .expect("the scene assembles");
        runtime.chassis_roots = roots;
        measure_actors(&bytes, &mut runtime, &report);
        let built = world::assemble(&bytes, &closure);
        built.install(&mut runtime, &report.statics);
        let names = closure.iter().map(|(name, _)| name.as_str());
        mercs_app::relief_install::install_sharing_shaped(
            &built,
            &mut runtime,
            scene,
            names,
            20.0,
            Recipe::CURRENT,
            Features::DEFAULT,
        )
        .expect("the relief");
        (runtime, report)
    };
    for scene in ["out3scn1", "out4scn1"] {
        let (on_origin, report) = measured(scene, ChassisRoots::OnOrigin);
        let (authored, _) = measured(scene, ChassisRoots::Authored);
        let index = report
            .actor_chassis
            .iter()
            .position(|name| name.eq_ignore_ascii_case("turrete"))
            .unwrap_or_else(|| panic!("{scene} spawns turrete"));
        let moved = on_origin.actor_volumes[index].expect("its volume");
        let was = authored.actor_volumes[index].expect("its volume");
        assert!(
            moved.centre.x.hypot(moved.centre.z) < 200.0,
            "{scene}: under the rule its volume's centre is on its origin: {moved:?}"
        );
        assert!(
            (was.centre.x.hypot(was.centre.z) - 9_293.0).abs() < 5.0,
            "{scene}: the control, as authored: {was:?}"
        );
        assert_eq!(
            moved.half_extents, was.half_extents,
            "{scene}: the same box"
        );
        assert_eq!(moved.centre.y, was.centre.y, "{scene}: at the same height");
        assert!(
            (moved.centre.y - moved.half_extents.y).abs() < 50.0,
            "{scene}: its foot on the actor's own height: {moved:?}"
        );
        // The ground under its whole square, where it now stands.
        let actor = on_origin.actors[index];
        let half = moved.half_extents.x.max(moved.half_extents.z);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        #[allow(clippy::cast_possible_truncation)]
        let n = (half / 500.0).ceil() as i32;
        for i in -n..=n {
            for j in -n..=n {
                #[allow(clippy::cast_precision_loss)]
                let h = on_origin.support.height_below(
                    actor.x + i as f32 * 500.0,
                    actor.z + j as f32 * 500.0,
                    1.0e7,
                );
                low = low.min(h);
                high = high.max(h);
            }
        }
        assert!(
            low.abs() < 1.0 && high.abs() < 1.0,
            "{scene}: the floor under its square is flat: {low} to {high}"
        );
        println!(
            "{scene}: turrete's volume {:.0} from its origin as authored, {:.0} under the rule; the ground under its square {low:.0} to {high:.0}",
            was.centre.x.hypot(was.centre.z),
            moved.centre.x.hypot(moved.centre.z),
        );
        // Every other actor's volume and muzzles are the same under both.
        for (other, name) in report.actor_chassis.iter().enumerate() {
            if other == index {
                continue;
            }
            assert_eq!(
                on_origin.actor_volumes[other], authored.actor_volumes[other],
                "{scene}: {name}'s volume"
            );
        }
    }
    // The loader: the named chassis's root on its origin, its height kept;
    // a chassis it does not name untouched.
    let root = |name: &str, place: RootPlace| {
        let model = chassis_model::geometry_placed(
            &bytes,
            name,
            chassis_model::NEAREST_DETAIL_LEVEL,
            place,
        );
        (
            model
                .node_origin(model.node_namespace_base + 1)
                .expect("a root"),
            model.triangles.len(),
            model.node_origins.clone(),
        )
    };
    let (moved, triangles, _) = root("turrete", RootPlace::OnOrigin);
    let (was, triangles_was, _) = root("turrete", RootPlace::Authored);
    assert_eq!(triangles, triangles_was);
    assert!(moved[0].abs() < 0.01 && moved[2].abs() < 0.01, "{moved:?}");
    assert!(
        (moved[1] - was[1]).abs() < 0.01,
        "its height kept: {moved:?} against {was:?}"
    );
    assert!((was[0].hypot(was[2]) - 9_296.1).abs() < 1.0, "{was:?}");
    assert_eq!(
        root("timbrwlf", RootPlace::OnOrigin).2,
        root("timbrwlf", RootPlace::Authored).2,
        "a chassis the rule does not name"
    );
}
