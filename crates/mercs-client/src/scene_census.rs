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
//! where it spawns) and one a path task.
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
    for tick in 0..=seconds * per_second {
        if tick % (10 * per_second) == 0 {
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
