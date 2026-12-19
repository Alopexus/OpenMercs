//! **Every object a scene places, and whether each world draws it** (an
//! instrument; archive-backed, `#[ignore]`d). For a report that a place is
//! missing from a mission: print what the archive places there before
//! judging a frame.
//!
//! ```text
//! MERCS_PRJ=.../MW2.PRJ MERCS_CENSUS_SCENE=rev1scn1 MERCS_CENSUS_OUT=<file.csv> \
//!   [MERCS_WORLD_ASSETS_DIR=<package roots>] \
//!   cargo test --release -p mercs-client --bin mercs-client -- --ignored --nocapture scene_census::
//! ```
//!
//! One row a placement of the world (static or scenery), from the
//! archive's own records: its resource and authored key, its `POLY`, the
//! static contact standing on it (`GT`: its name and hit points), where it
//! stands, how many faces it draws, what it hangs off, and whether each
//! world draws it at the mission's start: Classic draws every placement's
//! faces but a **destroyed form**, hidden at load with everything hanging
//! off it (`MissionWorld::placement_parents`), and a held craft before it
//! moves; Enhanced draws the same placements, some by a remade package
//! paired to it (`world_assets::pair`), whose `POLY` must be the
//! placement's own. Then one row an AI actor (its label, chassis and
//! where it spawns) and one a path task. `MERCS_CENSUS_NEAR=<x>,<z>,<r>`
//! (metres) prints every drawn face near a place, by placement and image.
//!
//! Beside it: where the actors and path tasks go (`where_the_actors_go`,
//! `MERCS_CENSUS_EVERY` seconds apart), what throws Enhanced's dust near a
//! place (`what_throws_dust`, `MERCS_CENSUS_WATCH`), one resource's
//! placements as resolved (`placements_of_a_resource`), every scene's faces
//! laid in one plane over each other (`every_scene_s_coincident_faces`), and
//! two of `med1scn1`'s faults pinned (its streets drawn once where two
//! copies cross; no dust from a nuke marker a truck carries).
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use crate::assembly;
use crate::world_assets;

/// The scene the census reads: `MERCS_CENSUS_SCENE`, else `rev1scn1`.
fn scene() -> String {
    std::env::var("MERCS_CENSUS_SCENE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "rev1scn1".to_owned())
}

/// Each placement's `POLY` name, by the resource (upper-cased) and its
/// authored key.
fn poly_names(bytes: &[u8], closure: &[(String, Vec<u8>)]) -> HashMap<(String, i16), String> {
    let mut out = HashMap::new();
    let Ok(group) = mercs_formats::prj_directory::parse_group(bytes, "POLY") else {
        return out;
    };
    let names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for placement in &resolved.placements {
            let Some(name) = u16::try_from(placement.record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id))
            else {
                continue;
            };
            out.entry((
                resource.name.to_ascii_uppercase(),
                placement.record.authored_instance_key,
            ))
            .or_insert_with(|| (*name).to_owned());
        }
    }
    out
}

/// A CSV field: quoted where it holds a comma or a quote.
fn field(text: &str) -> String {
    if text.contains([',', '"']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// **The census**: every placement, static contact, AI actor and path task
/// of `MERCS_CENSUS_SCENE`, with whether Classic and Enhanced draw each at
/// the start; written to `MERCS_CENSUS_OUT` as CSV when it is set.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ); remade packages by MERCS_WORLD_ASSETS_DIR"]
#[allow(clippy::too_many_lines)]
fn every_object_a_scene_places() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
    let scene = scene();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &scene);
    assert!(!closure.is_empty(), "{scene}: no closure");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let rules = crate::campaign::flight_rules(None);
    let (runtime, report) = assembly::assemble(
        &bytes,
        &closure,
        &groups,
        &crate::catalog,
        crate::stand_ins(&rules),
    )
    .expect("the scene assembles");
    let world = mercs_app::world::assemble(&bytes, &closure);
    let polys = poly_names(&bytes, &closure);

    // A destroyed form and everything hanging off it is hidden at load.
    let mut hidden: HashSet<(String, i16)> = report
        .statics
        .iter()
        .filter(|s| s.destroyed_placement_key >= 0)
        .map(|s| (s.resource.clone(), s.destroyed_placement_key))
        .collect();
    loop {
        let more: Vec<(String, i16)> = world
            .placement_parents
            .iter()
            .filter(|(child, parent)| {
                !hidden.contains(*child) && hidden.contains(&(child.0.clone(), **parent))
            })
            .map(|(child, _)| child.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        hidden.extend(more);
    }
    // Which static stands on which placement, and whose destroyed form is.
    let contacts: HashMap<(String, i16), &assembly::PlacedStatic> = report
        .statics
        .iter()
        .map(|s| ((s.resource.clone(), s.placement_key), s))
        .collect();
    let forms: HashMap<(String, i16), &assembly::PlacedStatic> = report
        .statics
        .iter()
        .filter(|s| s.destroyed_placement_key >= 0)
        .map(|s| ((s.resource.clone(), s.destroyed_placement_key), s))
        .collect();
    let tasks: HashMap<(String, i16), &mercs_app::world::WorldPathTask> = world
        .path_tasks
        .iter()
        .flat_map(|t| t.subtree.iter().map(move |k| ((t.resource.clone(), *k), t)))
        .collect();

    // Enhanced: the remade packages paired to this world, by placement.
    let enhanced = std::env::var(world_assets::DIR_LEVER).is_ok();
    let mut remade: BTreeMap<(String, i16), Vec<String>> = BTreeMap::new();
    let mut strays = 0;
    if enhanced {
        let dirs = world_assets::package_dirs(&world_assets::roots());
        let matched = world_assets::pair(
            &bytes,
            &closure,
            &world,
            &world_assets::SheetDraw::every(),
            &dirs,
        );
        println!(
            "census: {scene}: {} package directories, {} remade blocks paired",
            dirs.len(),
            matched.substitutes.len()
        );
        for substitute in &matched.substitutes {
            let own = world.placement_faces.get(&substitute.placement);
            let poly = polys.get(&substitute.placement).map_or("", String::as_str);
            // **A package replaces only its own object**: its POLY is the
            // placement's, and the faces it stands in for lie in the
            // placement's own run.
            let inside = own.is_some_and(|r| {
                substitute.original.start >= r.start && substitute.original.end <= r.end
            });
            if !substitute.package.poly.eq_ignore_ascii_case(poly) || !inside {
                strays += 1;
                println!(
                    "census: STRAY {} #{}: package {} (sheet {}) over POLY {poly}, faces {:?} of {:?}",
                    substitute.placement.0,
                    substitute.placement.1,
                    substitute.package.poly,
                    substitute.package.sheet,
                    substitute.original,
                    own
                );
            }
            remade
                .entry(substitute.placement.clone())
                .or_default()
                .push(format!(
                    "{}{}",
                    substitute.package.poly,
                    if substitute.package.sheet {
                        " (sheet)"
                    } else {
                        ""
                    }
                ));
        }
    }

    let mut csv = String::from(
        "kind,resource,key,poly,contact,hit_points,x_m,y_m,z_m,faces,parent,category,hidden_at_load,form_of,path_task,classic,enhanced,remade_by\n",
    );
    let mut pairs: Vec<&(String, i16)> = world.placement_faces.keys().collect();
    pairs.sort();
    let (mut drawn, mut forms_hidden) = (0, 0);
    for pair in pairs {
        let faces = world.placement_faces[pair].len();
        let at = world
            .placement_origins
            .get(pair)
            .copied()
            .unwrap_or([0.0; 3]);
        let poly = polys.get(pair).map_or("", String::as_str);
        let contact = contacts.get(pair);
        let is_hidden = hidden.contains(pair);
        let form_of = forms.get(pair).map(|s| s.placement_key);
        let task = tasks.get(pair);
        let held =
            task.is_some_and(|t| mercs_app::held_craft::unseen_until_moving(&t.resource, t.key));
        let classic = faces > 0 && !is_hidden && !held;
        let by = remade.get(pair).map(|v| v.join(" ")).unwrap_or_default();
        drawn += usize::from(classic);
        forms_hidden += usize::from(is_hidden);
        let enhanced_word = if !enhanced {
            "unknown"
        } else if !classic {
            "no"
        } else if by.is_empty() {
            "original"
        } else {
            "remade"
        };
        let _ = writeln!(
            csv,
            "placement,{},{},{},{},{},{:.1},{:.1},{:.1},{faces},{},{},{is_hidden},{},{},{classic},{enhanced_word},{}",
            pair.0,
            pair.1,
            field(poly),
            field(contact.map_or("", |s| s.name.as_str())),
            contact.map_or(String::new(), |s| s.hit_points.to_string()),
            at[0] / 100.0,
            at[1] / 100.0,
            at[2] / 100.0,
            world
                .placement_parents
                .get(pair)
                .map_or(String::new(), ToString::to_string),
            world
                .placement_categories
                .get(pair)
                .map_or(String::new(), |c| format!("0x{c:02X}")),
            form_of.map_or(String::new(), |k| k.to_string()),
            task.map_or(String::new(), |t| format!("{} #{}", t.resource, t.key)),
            field(&by),
        );
    }
    for actor in &runtime.ai {
        let index = actor.actor_index;
        let p = actor.mech.position;
        let _ = writeln!(
            csv,
            "actor,{},{index},{},{},,{:.1},{:.1},{:.1},,group {},,false,,,true,{},",
            report.actor_chassis.get(index).map_or("", String::as_str),
            field(
                report
                    .actor_configurations
                    .get(index)
                    .map_or("", String::as_str)
            ),
            field(report.actor_labels.get(index).map_or("", String::as_str)),
            p.x / 100.0,
            p.y / 100.0,
            p.z / 100.0,
            actor.group,
            if enhanced { "true" } else { "unknown" },
        );
    }
    let player = runtime.pilots[0].mech.position;
    let _ = writeln!(
        csv,
        "player,{},0,{},,,{:.1},{:.1},{:.1},,,,false,,,true,{},",
        report.player_configuration,
        field(&report.player_configuration),
        player.x / 100.0,
        player.y / 100.0,
        player.z / 100.0,
        if enhanced { "true" } else { "unknown" },
    );
    for task in &world.path_tasks {
        for (n, point) in task.points.iter().enumerate() {
            // A point is in the placement's space; the world's is its place.
            let at = task.space.apply(point.position.map(f64::from));
            let _ = writeln!(
                csv,
                "path_point,{},{},{},,,{:.1},{:.1},{:.1},,,,,,{} #{} point {n},,,",
                task.resource,
                task.key,
                field(
                    polys
                        .get(&(task.resource.clone(), task.key))
                        .map_or("", String::as_str)
                ),
                at[0] / 100.0,
                at[1] / 100.0,
                at[2] / 100.0,
                task.resource,
                task.key,
            );
        }
    }
    // `MERCS_CENSUS_NEAR=<x>,<z>,<r>` (metres): every drawn face of the
    // world with a corner within `r` of the place, by its placement, its
    // image and its corners, to attribute a pixel to a face.
    if let Some([x, z, r]) = std::env::var("MERCS_CENSUS_NEAR").ok().and_then(|v| {
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        <[f32; 3]>::try_from(n).ok()
    }) {
        let owner = |face: usize| {
            world
                .placement_faces
                .iter()
                .find(|(_, range)| range.contains(&face))
                .map(|(key, _)| key.clone())
        };
        for (index, face) in world.faces.iter().enumerate() {
            let corners = &face.positions[..face.corners.min(face.positions.len())];
            if !corners
                .iter()
                .any(|p| (p.x / 100.0 - x).hypot(p.z / 100.0 - z) <= r)
            {
                continue;
            }
            let key = owner(index);
            let poly = key
                .as_ref()
                .and_then(|k| polys.get(k))
                .map_or("", String::as_str);
            let image = face
                .image
                .and_then(|i| world.image_names.get(i).cloned().flatten())
                .unwrap_or_default();
            let mut line = format!(
                "near: face {index} {} #{} {poly} image {image} channel 0x{:03X}:",
                key.as_ref().map_or("", |k| k.0.as_str()),
                key.as_ref().map_or(-1, |k| k.1),
                face.channel
            );
            for p in corners {
                let _ = write!(
                    line,
                    " ({:.2},{:.3},{:.2})",
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0
                );
            }
            println!("{line}");
        }
    }
    let statics_named: BTreeMap<&str, usize> =
        report.statics.iter().fold(BTreeMap::new(), |mut m, s| {
            *m.entry(s.name.as_str()).or_default() += 1;
            m
        });
    println!(
        "census: {scene}: {} placements ({drawn} drawn at the start, {forms_hidden} hidden at load), {} static contacts {statics_named:?}, {} AI actors, {} path tasks; Enhanced {}, {strays} remade blocks over another object",
        world.placement_faces.len(),
        report.statics.len(),
        runtime.ai.len(),
        world.path_tasks.len(),
        if enhanced {
            format!("{} placements remade", remade.len())
        } else {
            "not read (no packages named)".to_owned()
        }
    );
    print!("{csv}");
    if let Ok(out) = std::env::var("MERCS_CENSUS_OUT") {
        std::fs::write(&out, &csv).expect("the census writes");
        println!("census: written to {out}");
    }
    assert!(!world.placement_faces.is_empty());
    assert_eq!(strays, 0, "a remade package drawn over another object");
}

/// **Where the AI actors go** with nobody at the controls: the mission of
/// `MERCS_CENSUS_SCENE` built as a flight is, stepped for
/// `MERCS_CENSUS_SECONDS` (240 by default), and every AI actor's position,
/// in metres, printed every ten seconds; written to `MERCS_CENSUS_TRACK`
/// as CSV when it is set. The player's Mech stands where it starts.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ)"]
fn where_the_actors_go() {
    use mercs_app::runner::Simulation;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("MW2.PRJ");
    let scene = scene();
    let seconds: usize = std::env::var("MERCS_CENSUS_SECONDS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(240);
    let sound = crate::audio::SoundHost::null(&bytes);
    let crate::MissionBuild { mut client, .. } = crate::build_mission(
        &bytes,
        &path,
        std::slice::from_ref(&scene),
        None,
        None,
        sound,
    )
    .expect("the mission builds");
    let idle = mercs_app::input::ActionState::default();
    let mut csv = String::from("second,actor,label,x_m,y_m,z_m,destroyed\n");
    let per_second = 181;
    let every: usize = std::env::var("MERCS_CENSUS_EVERY")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(10);
    for tick in 0..=seconds * per_second {
        if tick % (every.max(1) * per_second) == 0 {
            let second = tick / per_second;
            for actor in &client.runtime.ai {
                let index = actor.actor_index;
                let p = actor.mech.position;
                let label = client.actor_labels.get(index).map_or("", String::as_str);
                let _ = writeln!(
                    csv,
                    "{second},{index},{},{:.1},{:.1},{:.1},{}",
                    field(label),
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0,
                    actor.mech.destroyed
                );
            }
            let runtime = &client.runtime;
            for (index, task) in runtime.path_tasks.iter().enumerate() {
                let place = crate::incline::path(task, &runtime.support)
                    .multiply(&task.load_inverse.orthogonal_inverse());
                let at = place.apply([0.0; 3]);
                let _ = writeln!(
                    csv,
                    "{second},task {index},{},{:.1},{:.1},{:.1},{}",
                    field(
                        &client
                            .world
                            .path_tasks
                            .get(index)
                            .map_or(String::new(), |t| format!("{} #{}", t.resource, t.key))
                    ),
                    at[0] / 100.0,
                    at[1] / 100.0,
                    at[2] / 100.0,
                    task.unposed
                );
            }
            let p = client.runtime.pilots[0].mech.position;
            let _ = writeln!(
                csv,
                "{second},player,,{:.1},{:.1},{:.1},{}",
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                client.runtime.pilots[0].mech.destroyed
            );
        }
        Simulation::step(&mut client, &idle);
    }
    print!("{csv}");
    if let Ok(out) = std::env::var("MERCS_CENSUS_TRACK") {
        std::fs::write(&out, &csv).expect("the track writes");
        println!("census: track written to {out}");
    }
    assert!(!client.runtime.ai.is_empty());
}

/// **What throws dust where the actors go** (an instrument): the mission
/// of `MERCS_CENSUS_SCENE` flown unattended for `MERCS_CENSUS_SECONDS`
/// (90 by default), and at each step every class-1 actor (the walkers
/// Enhanced's atmospherics read) and every path task within
/// `MERCS_CENSUS_WATCH=<x>,<z>,<r>` (metres) printed with what the dust
/// code reads under it: its place, the support under it, how far over
/// that it stands, and the atmospherics' kicks and rings held. A line on
/// each step a kick or ring is thrown, and every half second otherwise.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ)"]
fn what_throws_dust() {
    use mercs_app::runner::Simulation;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("MW2.PRJ");
    let scene = scene();
    let seconds: i32 = std::env::var("MERCS_CENSUS_SECONDS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(90);
    let [wx, wz, wr] = std::env::var("MERCS_CENSUS_WATCH")
        .ok()
        .and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            <[f32; 3]>::try_from(n).ok()
        })
        .unwrap_or([0.0, 0.0, 1.0e6]);
    let sound = crate::audio::SoundHost::null(&bytes);
    let crate::MissionBuild { mut client, .. } = crate::build_mission(
        &bytes,
        &path,
        std::slice::from_ref(&scene),
        None,
        None,
        sound,
    )
    .expect("the mission builds");
    println!(
        "dust: {scene}: atmospherics held at the start {:?}",
        client.atmospherics.held()
    );
    let idle = mercs_app::input::ActionState::default();
    let near = |x: f32, z: f32| (x / 100.0 - wx).hypot(z / 100.0 - wz) <= wr;
    let mut held = client.atmospherics.held();
    let (mut kicks, mut rings) = (0, 0);
    for tick in 0..seconds * 181 {
        Simulation::step(&mut client, &idle);
        let now = client.atmospherics.held();
        let thrown = now.0 > held.0 || now.1 > held.1;
        kicks += now.0.saturating_sub(held.0);
        rings += now.1.saturating_sub(held.1);
        held = now;
        if !thrown && tick % 90 != 0 {
            continue;
        }
        let runtime = &client.runtime;
        let mut lines = Vec::new();
        for actor in runtime
            .ai
            .iter()
            .filter(|a| a.mech.spec.actor_class == 1 && !a.mech.destroyed)
        {
            let p = actor.mech.position;
            if !near(p.x, p.z) {
                continue;
            }
            let ground = runtime.support.height_below(p.x, p.z, p.y + 200.0);
            lines.push(format!(
                "actor {} {} at ({:.2},{:.3},{:.2}) support {:.3} over {:.3}",
                actor.actor_index,
                client
                    .actor_chassis
                    .get(actor.actor_index)
                    .map_or("", String::as_str),
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                ground / 100.0,
                (p.y - ground) / 100.0
            ));
        }
        for (index, task) in runtime.path_tasks.iter().enumerate() {
            let at = crate::incline::path(task, &runtime.support)
                .multiply(&task.load_inverse.orthogonal_inverse())
                .apply([0.0; 3]);
            #[allow(clippy::cast_possible_truncation)]
            let (x, y, z) = (at[0] as f32, at[1] as f32, at[2] as f32);
            if task.unposed || !near(x, z) {
                continue;
            }
            lines.push(format!(
                "task {index} at ({:.2},{:.3},{:.2})",
                x / 100.0,
                y / 100.0,
                z / 100.0
            ));
        }
        if lines.is_empty() && !thrown {
            continue;
        }
        println!(
            "dust: tick {tick} ({:.2} s) held {now:?}{}: {}",
            f64::from(tick) / 181.0,
            if thrown { " THROWN" } else { "" },
            lines.join("; ")
        );
    }
    println!("dust: {scene}: {kicks} kicks and {rings} rings thrown in {seconds} s");
}

/// **A nuke marker carried on a truck's roof throws no dust when it comes
/// down** (`med1scn1`). The scene's two invisible anchors, `DUMBFUCK`
/// "Boom" (`MissionRuntime::nuke_markers`), stand on the paved crossing
/// north-east of the clinic, where every medical truck turns north; a truck
/// drives under them, the simulation stands them on its roof (3 m) and lets
/// them fall back when it has passed. Enhanced's atmospherics read every
/// class-1 actor as a Mech, so each fall was a Mech landing: a ring and a
/// kick of dust on the road, out of nothing anybody can see. The control:
/// the marker does ride the roof and fall from higher than the landing's
/// measure ([`crate::atmospherics::AIRBORNE`]), so a quiet crossing is not
/// a scene where nothing happened.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ)"]
fn a_nuke_marker_carried_on_a_truck_throws_no_dust() {
    use mercs_app::runner::Simulation;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("MW2.PRJ");
    let sound = crate::audio::SoundHost::null(&bytes);
    let crate::MissionBuild { mut client, .. } =
        crate::build_mission(&bytes, &path, &["med1scn1".to_owned()], None, None, sound)
            .expect("the mission builds");
    let markers: Vec<usize> = client
        .runtime
        .ai
        .iter()
        .filter(|a| {
            client
                .runtime
                .nuke_markers
                .get(a.actor_index)
                .copied()
                .unwrap_or(false)
        })
        .map(|a| a.actor_index)
        .collect();
    assert_eq!(markers.len(), 2, "med1scn1 places two nuke markers");
    let idle = mercs_app::input::ActionState::default();
    // The first truck passes under them at about 56 s and is gone by 60.
    let (mut highest, mut thrown) = (0.0f32, 0usize);
    let mut held = client.atmospherics.held();
    for _ in 0..62 * 181 {
        Simulation::step(&mut client, &idle);
        let runtime = &client.runtime;
        for actor in runtime
            .ai
            .iter()
            .filter(|a| markers.contains(&a.actor_index))
        {
            let p = actor.mech.position;
            let support = runtime.support.height_below(p.x, p.z, p.y + 200.0);
            highest = highest.max(p.y - support);
        }
        let now = client.atmospherics.held();
        thrown += now.0.saturating_sub(held.0) + now.1.saturating_sub(held.1);
        held = now;
    }
    println!(
        "dust: the markers rose {:.2} m over their support at most; {thrown} kicks and rings thrown",
        highest / 100.0
    );
    assert!(
        highest > crate::atmospherics::AIRBORNE,
        "the control: a truck carried a marker up and it fell ({:.2} m)",
        highest / 100.0
    );
    assert_eq!(thrown, 0, "a nuke marker's fall throws no dust");
}

/// The world of `scene` assembled with the flight's default corrections,
/// and with `coincident` over them.
fn world_with(
    bytes: &[u8],
    scene: &str,
    coincident: mercs_app::coincident_faces::Coincident,
) -> mercs_app::world::MissionWorld {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    mercs_app::world::assemble_with(
        bytes,
        &closure,
        mercs_app::world_repairs::AssembleOptions {
            coincident,
            ..mercs_app::world_repairs::AssembleOptions::default()
        },
    )
}

/// **`med1scn1`'s streets draw one surface where two copies cross**
/// (`mercs_app::coincident_faces`). `MED1ARE8` lays `TL1IVARD` four times
/// round the clinic; as authored, the copies' `ASPHALT0` faces lie in one
/// plane over each other at the four crossings and along the two eastern
/// legs, and the pavement shimmers there in both presets. The control: the
/// authored world has them (the measure is the drawn faces', not the
/// correction's own). And nothing the simulation reads moves: the
/// collision triangles are the same either way.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ)"]
fn med1scn1_s_streets_draw_one_surface_where_two_copies_cross() {
    use mercs_app::coincident_faces::{Coincident, coinciding};
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
    let streets = |world: &mercs_app::world::MissionWorld| -> Vec<(usize, usize, f64)> {
        coinciding(&world.faces)
            .into_iter()
            .filter(|&(a, _, _)| {
                world.faces[a]
                    .image
                    .and_then(|i| world.image_names.get(i).cloned().flatten())
                    .is_some_and(|name| name == "ASPHALT0")
            })
            .collect()
    };
    let authored = world_with(&bytes, "med1scn1", Coincident::Authored);
    let before = streets(&authored);
    for (a, b, m2) in &before {
        println!("coincident: authored faces {a} and {b} share {m2:.1} m2");
    }
    assert!(
        before.len() >= 5,
        "the control: the authored streets lie over each other ({} pairs)",
        before.len()
    );
    let world = world_with(&bytes, "med1scn1", Coincident::OneSurface);
    let after = streets(&world);
    println!(
        "coincident: {} pairs authored, {} drawn; {:?}",
        before.len(),
        after.len(),
        world.coincident
    );
    assert!(after.is_empty(), "drawn twice still: {after:?}");
    assert!(world.coincident.clipped > 0);
    let corners = |w: &mercs_app::world::MissionWorld| -> Vec<[f32; 9]> {
        w.triangles
            .iter()
            .map(|t| {
                let p = t.positions;
                [
                    p[0].x, p[0].y, p[0].z, p[1].x, p[1].y, p[1].z, p[2].x, p[2].y, p[2].z,
                ]
            })
            .collect()
    };
    assert!(
        corners(&world) == corners(&authored),
        "the collision triangles are the authored ones"
    );
}

/// **Every mission scene's faces laid in one plane over each other** (an
/// instrument): for each scene, the pairs of drawn faces with one surface
/// that coincide as authored and as drawn under the correction, and what
/// the correction cut. The scenes sharing `med1scn1`'s cause are those it
/// cut in.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ); walks every mission scene"]
fn every_scene_s_coincident_faces() {
    use mercs_app::coincident_faces::{Coincident, coinciding};
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
    let resources = assembly::bwd_resources(&bytes);
    let (mut scenes, mut cut_in) = (0, Vec::new());
    for scene in assembly::mission_scenes(&resources) {
        let authored = world_with(&bytes, &scene, Coincident::Authored);
        let world = world_with(&bytes, &scene, Coincident::OneSurface);
        let (before, after) = (coinciding(&authored.faces), coinciding(&world.faces));
        scenes += 1;
        if before.is_empty() && after.is_empty() && world.coincident.clipped == 0 {
            continue;
        }
        let name = |w: &mercs_app::world::MissionWorld, f: usize| {
            w.faces[f]
                .image
                .and_then(|i| w.image_names.get(i).cloned().flatten())
                .unwrap_or_default()
        };
        let m2 = |pairs: &[(usize, usize, f64)]| pairs.iter().map(|p| p.2).sum::<f64>();
        println!(
            "coincident: {scene}: {} pairs ({:.0} m2) authored, {} pairs ({:.0} m2) drawn; cut {} faces into {} pieces ({:.0} m2): {:?}",
            before.len(),
            m2(&before),
            after.len(),
            m2(&after),
            world.coincident.clipped,
            world.coincident.pieces,
            world.coincident.hidden_m2,
            world.coincident.models
        );
        for (a, b, shared) in &after {
            println!(
                "coincident:   {scene} still: faces {a} ({}) and {b} ({}) share {shared:.1} m2 at {:.2} m",
                name(&world, *a),
                name(&world, *b),
                world.faces[*a].positions[0].y / 100.0
            );
        }
        if world.coincident.clipped > 0 {
            for (a, b, shared) in &before {
                println!(
                    "coincident:   {scene} authored: faces {a} ({}) and {b} ({}) share {shared:.1} m2 at {:.2} m",
                    name(&authored, *a),
                    name(&authored, *b),
                    authored.faces[*a].positions[0].y / 100.0
                );
            }
            cut_in.push(scene.clone());
        }
    }
    println!(
        "coincident: {scenes} scenes; the correction cut in {}: {cut_in:?}",
        cut_in.len()
    );
}

/// **One resource's placements as resolved** (an instrument):
/// `MERCS_CENSUS_SCENE`'s resource `MERCS_CENSUS_RESOURCE`, each placement's
/// key, model, node kind, space and attachment.
#[test]
#[ignore = "needs an original MW2.PRJ (MERCS_PRJ)"]
fn placements_of_a_resource() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
    let want = std::env::var("MERCS_CENSUS_RESOURCE").unwrap_or_default();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &scene());
    for resource in mercs_assets::scene::resolve_closure(&closure) {
        if !resource.name.eq_ignore_ascii_case(&want) {
            continue;
        }
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for (n, p) in resolved.placements.iter().enumerate() {
            println!(
                "placement {n}: key {} geometry {} node kind {} flags 0x{:X} space {:?} attachment {:?}",
                p.record.authored_instance_key,
                p.record.geometry_id,
                p.record.authored_node_kind,
                p.record.flags,
                p.space,
                p.attachment
            );
        }
    }
}
