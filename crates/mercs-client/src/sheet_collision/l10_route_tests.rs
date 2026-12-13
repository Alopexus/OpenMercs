// L10: the owner's flight on tra3scn1 (stage 6, his Q10: "Sgt Unther
// (Dead-Eye) gets stuck on some of the geometry on tra3 along the way to Nav
// Alpha") replayed with no window, as `--replay-check` replays it: every
// actor's route, the updates each ends against the world and where, and
// the remade sheet triangles under each place it was held. A measurement,
// printed.
//
// MERCS_L10_FLIGHT names the recording. With MERCS_L10_SHEETS=packages the
// recording's remade sheets are swapped for the packages' in
// MERCS_WORLD_ASSETS_DIR (the same blocks, the new carve), so the flight's
// start is flown again over them: the player's controls are the
// recording's, the rest follows the new ground (the checkpoints part, as
// they must). MERCS_L10_TICKS ends it early.
use super::*;
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;

/// A place sampled once a second; contact runs and their places.
#[derive(Debug, Default)]
struct Route {
    name: String,
    group: u8,
    lancemate: bool,
    track: Vec<(i32, Vector3)>,
    against: u32,
    /// (first tick, updates, place at the first) of each run of updates
    /// against the world.
    runs: Vec<(i32, u32, Vector3)>,
}

/// The remade sheet triangles whose plan lies within `reach` of `at`: their
/// count and slopes (degrees from level), steepest first.
fn slopes_near(
    placed: &[sheet_collision::PlacedSheet],
    at: Vector3,
    reach: f32,
) -> Vec<(f32, String)> {
    let mut out = Vec::new();
    for sheet in placed {
        for t in &sheet.triangles {
            let near = t.iter().any(|c| (c.x - at.x).hypot(c.z - at.z) < reach) || {
                let cx = (t[0].x + t[1].x + t[2].x) / 3.0;
                let cz = (t[0].z + t[1].z + t[2].z) / 3.0;
                (cx - at.x).hypot(cz - at.z) < reach
            };
            if !near {
                continue;
            }
            let n = winding(t);
            let slope = n.y.abs().clamp(0.0, 1.0).acos().to_degrees();
            out.push((slope, sheet.poly.clone()));
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "L10 measurement; set MERCS_PRJ, MERCS_WORLD_ASSETS_DIR and MERCS_L10_FLIGHT; run alone"]
fn l10_a_recorded_flight_s_actors_against_the_world() {
    let Ok(file) = std::env::var("MERCS_L10_FLIGHT") else {
        println!("L10: skipped; MERCS_L10_FLIGHT names a recorded flight");
        return;
    };
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let mut flight =
        crate::flight_record::Flight::load(std::path::Path::new(&file)).expect("the flight loads");
    let scene = flight.header.arguments[0].clone();
    let (closure, world) = mission(&bytes, &scene);
    let recorded: Vec<String> = flight
        .header
        .remade_sheets
        .iter()
        .map(|s| s.poly.clone())
        .collect();
    let placed = sheet_collision::place(&bytes, &closure, &world, &packages());
    let swap = std::env::var("MERCS_L10_SHEETS").is_ok_and(|v| v == "packages");
    if swap {
        let records: Vec<_> = placed
            .records
            .iter()
            .filter(|record| recorded.contains(&record.poly))
            .map(|record| RecordedSheet::of(record, sheet_collision::CHUNK_TRIANGLES))
            .collect();
        assert_eq!(
            records.len(),
            recorded.len(),
            "{scene}: the packages hold every sheet the recording collided with"
        );
        let changed = records
            .iter()
            .filter(|r| !flight.header.remade_sheets.contains(r))
            .count();
        println!(
            "L10 {scene}: the recording's {} remade sheets swapped for the packages' ({changed} differ)",
            records.len()
        );
        flight.header.set_remade_sheets(&records);
    } else if std::env::var("MERCS_L10_SHEETS").is_ok_and(|v| v == "original") {
        // The control: the same controls over the archive's own sheets.
        println!(
            "L10 {scene}: the recording's {} remade sheets taken out: the archive's sheets",
            recorded.len()
        );
        flight.header.set_remade_sheets(&[]);
    } else {
        println!(
            "L10 {scene}: the recording's own {} remade sheets",
            recorded.len()
        );
    }
    let sheets: Vec<_> = placed
        .placed
        .iter()
        .filter(|s| recorded.contains(&s.poly))
        .cloned()
        .collect();
    let end = std::env::var("MERCS_L10_TICKS")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .map_or(flight.end_tick, |t| t.min(flight.end_tick));
    let sound = crate::audio::SoundHost::null(&bytes);
    let built = crate::replay_mission(&bytes, &path, flight, sound).expect("the replay builds");
    let mut client = built.client;
    // MERCS_L10_PROBE=ground: the avoidance probe follows the ground ahead
    // (`relief_ai::AiProbe::Ground`), a trial of L10's routing rule.
    if std::env::var("MERCS_L10_PROBE").is_ok_and(|v| v == "ground") {
        client.runtime.relief_ai.probe = mercs_sim::mission_runtime::relief_ai::AiProbe::Ground;
        println!("L10 {scene}: the avoidance probe follows the ground (a trial)");
    }
    let mut routes: Vec<Route> = client
        .runtime
        .ai
        .iter()
        .map(|actor| Route {
            name: client
                .actor_labels
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default(),
            group: actor.group,
            lancemate: actor.group == client.runtime.pilots[0].group,
            ..Route::default()
        })
        .collect();
    for (at, actor) in client.runtime.ai.iter().enumerate() {
        println!(
            "L10 {scene} AI {at}: chassis {:?}, label {:?}, group {} (the player's {})",
            client.actor_chassis.get(actor.actor_index),
            client.actor_labels.get(actor.actor_index),
            actor.group,
            client.runtime.pilots[0].group
        );
    }
    // MERCS_L10_WATCH=<AI index>: that actor once a second, with its drive
    // and the updates it ended against the world in that second.
    let watch = std::env::var("MERCS_L10_WATCH")
        .ok()
        .and_then(|v| v.parse::<usize>().ok());
    let mut second_contacts = 0u32;
    let mut run = vec![0u32; routes.len()];
    let idle = ActionState::default();
    while client.runtime.tick < end {
        client.step(&idle);
        let tick = client.runtime.tick;
        if let Some(w) = watch
            && let Some(actor) = client.runtime.ai.get(w)
        {
            if actor.collision.collided() && actor.collision.partner.is_none() {
                second_contacts += 1;
            }
            if tick % 181 == 0 {
                let p = actor.mech.position;
                println!(
                    "L10 watch {:.0} s: ({:.1}, {:.1}, {:.1}) m heading {:.1}, throttle {:.2} turn {:.2}, supported {}, state {}, nav {}, against the world {second_contacts} of 181",
                    tick as f32 / 181.0,
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0,
                    actor.mech.heading_degrees,
                    actor.input.throttle,
                    actor.input.turn,
                    actor.mech.supported,
                    actor.rules.state,
                    actor.nav_cursor
                );
                second_contacts = 0;
            }
        }
        for (at, actor) in client.runtime.ai.iter().enumerate() {
            let route = &mut routes[at];
            if actor.collision.collided() && actor.collision.partner.is_none() {
                route.against += 1;
                if run[at] == 0 {
                    route.runs.push((tick, 0, actor.mech.position));
                }
                run[at] += 1;
                if let Some(last) = route.runs.last_mut() {
                    last.1 = run[at];
                }
            } else {
                run[at] = 0;
            }
            if tick % 181 == 0 {
                route.track.push((tick, actor.mech.position));
            }
        }
    }
    // Where the watched actor ends: the remade triangles within 6 m in plan
    // (the packages' placed sheets), and the archive's faces of the same
    // sheets there (the scenery targets' polygons), each with its slope and
    // height span.
    if let Some(actor) = watch.and_then(|w| client.runtime.ai.get(w)) {
        let p = actor.mech.position;
        let near = |t: &[Vector3; 3]| {
            let cx = (t[0].x + t[1].x + t[2].x) / 3.0;
            let cz = (t[0].z + t[1].z + t[2].z) / 3.0;
            // Or the point lies inside it in plan (an archive face is far
            // larger than 6 m).
            let side =
                |a: &Vector3, b: &Vector3| (b.x - a.x) * (p.z - a.z) - (b.z - a.z) * (p.x - a.x);
            let (s0, s1, s2) = (side(&t[0], &t[1]), side(&t[1], &t[2]), side(&t[2], &t[0]));
            let inside =
                (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0);
            inside
                || t.iter().any(|c| (c.x - p.x).hypot(c.z - p.z) < 600.0)
                || (cx - p.x).hypot(cz - p.z) < 600.0
        };
        let describe = |t: &[Vector3; 3]| {
            let n = winding(t);
            let lo = t.iter().map(|c| c.y).fold(f32::MAX, f32::min) / 100.0;
            let hi = t.iter().map(|c| c.y).fold(f32::MIN, f32::max) / 100.0;
            format!(
                "{:.1} deg (normal {:.2},{:.2},{:.2}; {lo:.1}..{hi:.1} m)",
                n.y.abs().clamp(0.0, 1.0).acos().to_degrees(),
                n.x,
                n.y,
                n.z
            )
        };
        for sheet in &sheets {
            let remade: Vec<String> = sheet
                .triangles
                .iter()
                .filter(|t| near(t))
                .map(describe)
                .collect();
            if remade.is_empty() {
                continue;
            }
            println!(
                "L10 {scene} the watched actor ends at ({:.1}, {:.1}, {:.1}) m heading {:.1} over {}: remade triangles within 6 m: {}",
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                actor.mech.heading_degrees,
                sheet.poly,
                remade.join("; ")
            );
            let target = world.scenery[sheet.scenery];
            if let Some(range) = target.polygons {
                let original: Vec<String> = world.scenery_polygons
                    [range.start as usize..(range.start + range.count) as usize]
                    .iter()
                    .filter(|t| near(t))
                    .map(describe)
                    .collect();
                println!(
                    "L10 {scene} the archive's faces of {} within 6 m: {}",
                    sheet.poly,
                    original.join("; ")
                );
            }
        }
    }
    if let Some(playback) = &client.flight_playback {
        println!(
            "L10 {scene}: replayed to tick {} of {}; {} checkpoints matched, drifted at {:?}",
            client.runtime.tick, playback.flight.end_tick, playback.matched, playback.diverged_at
        );
    }
    for (at, route) in routes.iter().enumerate() {
        let walked: f32 = route
            .track
            .windows(2)
            .map(|w| (w[1].1.x - w[0].1.x).hypot(w[1].1.z - w[0].1.z))
            .sum::<f32>()
            / 100.0;
        let longest = route.runs.iter().map(|r| r.1).max().unwrap_or(0);
        println!(
            "L10 {scene} AI {at} '{}' group {}{}: walked {walked:.0} m; {} updates against the world in {} runs, longest {longest}",
            route.name,
            route.group,
            if route.lancemate {
                " (a lancemate)"
            } else {
                ""
            },
            route.against,
            route.runs.len()
        );
        if route.lancemate || route.against > 0 {
            let track: Vec<String> = route
                .track
                .iter()
                .step_by(5)
                .map(|(t, p)| {
                    format!(
                        "{}:({:.0},{:.0},{:.0})",
                        t / 181,
                        p.x / 100.0,
                        p.y / 100.0,
                        p.z / 100.0
                    )
                })
                .collect();
            println!(
                "L10 {scene} AI {at} track (s:(x,y,z) m every 5 s): {}",
                track.join(" ")
            );
        }
        let mut long: Vec<_> = route.runs.iter().filter(|r| r.1 >= 20).collect();
        long.sort_by_key(|r| std::cmp::Reverse(r.1));
        for (tick, updates, p) in long.iter().take(12) {
            let near = slopes_near(&sheets, *p, 800.0);
            let steep = near.iter().filter(|s| s.0 >= 45.0).count();
            println!(
                "L10 {scene} AI {at} held {updates} updates from {:.1} s at ({:.1}, {:.1}, {:.1}) m; within 8 m {} sheet triangles ({steep} past 45 deg), steepest {:?}",
                *tick as f32 / 181.0,
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                near.len(),
                near.iter()
                    .take(6)
                    .map(|s| format!("{:.1} {}", s.0, s.1))
                    .collect::<Vec<_>>()
            );
        }
    }
}
