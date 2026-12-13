// R10: a recorded flight replayed with no window, as `--replay-check`
// replays it, and every AI actor traced against what its avoidance pass
// saw: speed and throttle, the pass's cached obstacle and what it is (an
// actor, a structure's box, a surface, a relief tile), each probe's
// recovered hit and the hit the pass was handed (L10's ground ray), stalls,
// contacts with the world and what stands there, turn-backs and its goals.
// A measurement, printed (the owner's stage 7 Q12 and Q21: Dead-Eye "slows
// down and struggles a bit at the lip" on tra3; bet4's "hostile vehicles
// within the city are terrible at navigating around the buildings").
//
// MERCS_R10_FLIGHT names the recording; MERCS_R10_TICKS ends it early;
// MERCS_R10_CRAFT=after flies the craft under R13's RULE 63 (a trial);
// MERCS_R10_STEER=round|recovered sets the steering rule against the
// recording's (a trial: the replay then parts from its checkpoints, as it
// must); MERCS_R10_SIDE=centre|clear the recovered pass's side (R11's
// correction, a trial likewise); MERCS_R10_WATCH=<AI index>[,<AI index>...] prints those actors tick
// by tick; MERCS_R10_OUT=<folder> writes per-second rows for every actor
// (`seconds.tsv`), the watched actors' ticks (`ticks.tsv`) and the
// summary (`summary.txt`).
use super::*;
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mission_runtime::relief_ai::ProbeTrace;
use mercs_sim::mission_runtime::{MissionRuntime, SCENERY_TARGET_BASE};
use std::fmt::Write as _;

/// What a blocking id names.
fn kind_of(runtime: &MissionRuntime, id: u32) -> &'static str {
    if id < SCENERY_TARGET_BASE {
        return "actor";
    }
    let index = (id - SCENERY_TARGET_BASE) as usize;
    if runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)) {
        return "relief";
    }
    match runtime.scenery.get(index) {
        Some(target) if target.polygons.is_some() => "surface",
        Some(_) => "box",
        None => "unknown",
    }
}

/// What stands where an actor touched the world: the scenery whose box,
/// widened 3 m in plan, holds its position between its feet and 10 m up.
fn touched(runtime: &MissionRuntime, p: Vector3) -> &'static str {
    let mut best = "none";
    for (index, target) in runtime.scenery.iter().enumerate() {
        let margin = 300.0;
        if p.x < target.min.x - margin
            || p.x > target.max.x + margin
            || p.z < target.min.z - margin
            || p.z > target.max.z + margin
            || p.y + 1000.0 < target.min.y
            || p.y > target.max.y + 50.0
        {
            continue;
        }
        let kind = if runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)) {
            "relief"
        } else if target.polygons.is_some() {
            "surface"
        } else {
            "box"
        };
        // A structure's box wins over the ground it stands on.
        if kind == "box" {
            return "box";
        }
        if best == "none" || kind == "surface" {
            best = kind;
        }
    }
    best
}

/// One avoidance episode: from the pass caching an obstacle to dropping it.
#[derive(Debug, Clone)]
struct Episode {
    start: i32,
    end: Option<i32>,
    at: Vector3,
    kind: &'static str,
    side: i16,
    speed_in: f32,
    speed_min: f32,
    speed_sum: f64,
    ticks: u32,
    crawl: u32,
    contacts: u32,
}

#[derive(Debug, Default)]
struct Actor {
    name: String,
    chassis: String,
    class: i32,
    group: u8,
    lancemate: bool,
    /// (tick, position) once a second.
    track: Vec<(i32, Vector3)>,
    speeds: Vec<f32>,
    episodes: Vec<Episode>,
    contacts_world: u32,
    contacts_actor: u32,
    contacts_by: [u32; 4],
    stalled_seconds: u32,
    commanded_seconds: u32,
    away_seconds: u32,
    turn_backs: u32,
    away_run: u32,
    nav: Vec<(i32, u16)>,
    first_attack: Option<i32>,
    crawl_ticks: u32,
    avoid_ticks: u32,
    probes: u64,
    probes_level_dismissed: u64,
    probes_replaced: u64,
    probes_by_kind: std::collections::BTreeMap<&'static str, u64>,
    /// Scenery standing where it touched the world, by index: contact ticks.
    touched_ids: std::collections::BTreeMap<usize, u32>,
    /// Per-second accumulators.
    second_throttle_min: f32,
    second_contacts: u32,
    second_crawl: u32,
}

fn contact_slot(kind: &str) -> usize {
    match kind {
        "box" => 0,
        "surface" => 1,
        "relief" => 2,
        _ => 3,
    }
}

fn mps(v: f32) -> f32 {
    v * 181.0 / 100.0
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "R10 measurement; set MERCS_PRJ and MERCS_R10_FLIGHT; run alone"]
fn r10_a_recorded_flight_s_ai_against_its_avoidance() {
    let Ok(file) = std::env::var("MERCS_R10_FLIGHT") else {
        println!("R10: skipped; MERCS_R10_FLIGHT names a recorded flight");
        return;
    };
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let flight =
        crate::flight_record::Flight::load(std::path::Path::new(&file)).expect("the flight loads");
    let scene = flight.header.arguments[0].clone();
    // Past the recording's end the flight runs on with the player idle
    // where he stopped (the stage 8 flights end soon after Dead-Eye meets
    // the lip): say so in the summary.
    let end = std::env::var("MERCS_R10_TICKS")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(flight.end_tick);
    let recorded_end = flight.end_tick;
    let out = std::env::var("MERCS_R10_OUT")
        .ok()
        .map(std::path::PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).expect("the output folder");
    }
    let watch: Vec<usize> = std::env::var("MERCS_R10_WATCH")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_default();
    let sound = crate::audio::SoundHost::null(&bytes);
    let built = crate::replay_mission(&bytes, &path, flight, sound).expect("the replay builds");
    let mut client = built.client;
    r10_trial_rule(&mut client.runtime, &scene);
    client.runtime.relief_ai.probe_trace = Some(Default::default());
    println!(
        "R10 {scene}: AI probe {:?}, steering {}",
        client.runtime.relief_ai.probe,
        r10_rule_name(&client.runtime)
    );

    let mut actors: Vec<Actor> = client
        .runtime
        .ai
        .iter()
        .map(|actor| Actor {
            name: client
                .actor_labels
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default(),
            chassis: client
                .actor_chassis
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default(),
            class: actor.mech.spec.actor_class,
            group: actor.group,
            lancemate: actor.group == client.runtime.pilots[0].group,
            second_throttle_min: f32::MAX,
            ..Actor::default()
        })
        .collect();
    let mut seconds = String::from(
        "ai\tname\ts\tx\ty\tz\tspeed\tthrottle_min\tstate\tmanoeuvre\tavoid\tside\tcrawl\tcontacts\ttarget_m\tbearing_err\n",
    );
    let mut ticks = String::from(
        "ai\ttick\tx\ty\tz\tspeed\tthrottle\tturn\theading\tavoid\tside\trefresh\tcontact\tstate\tmanoeuvre\tprobes\n",
    );
    let idle = ActionState::default();
    // R12's second follow-up: what the jump rule costs over the flight
    // (counts, then time: the client's steps and the rule's share).
    let _ = mercs_sim::jump_landing::stats::take();
    let mut step_nanos = 0_u128;
    let mut jet_ticks = 0_u64;
    let mut narrow_ticks: std::collections::BTreeMap<usize, u32> = Default::default();
    while client.runtime.tick < end {
        let started = std::time::Instant::now();
        client.step(&idle);
        step_nanos += started.elapsed().as_nanos();
        let runtime = &client.runtime;
        jet_ticks += runtime
            .ai
            .iter()
            .filter(|a| a.input.jump && !a.mech.destroyed)
            .count() as u64;
        let tick = runtime.tick;
        let trace: Vec<ProbeTrace> = runtime
            .relief_ai
            .probe_trace
            .as_ref()
            .map(|t| std::mem::take(&mut *t.borrow_mut()))
            .unwrap_or_default();
        for p in &trace {
            let mercs_sim::mission_runtime::Who::Ai(at) = p.prober else {
                continue;
            };
            let Some(a) = actors.get_mut(at) else {
                continue;
            };
            a.probes += 1;
            if p.level.is_some_and(|h| h.dismissed) {
                a.probes_level_dismissed += 1;
            }
            if p.handed != p.level {
                a.probes_replaced += 1;
            }
            if let Some(h) = p.handed.filter(|h| !h.dismissed) {
                *a.probes_by_kind.entry(kind_of(runtime, h.id)).or_default() += 1;
            }
        }
        for (at, actor) in runtime.ai.iter().enumerate() {
            let a = &mut actors[at];
            let p = actor.mech.position;
            let speed = mps(actor
                .mech
                .motion_x
                .velocity
                .hypot(actor.mech.motion_z.velocity));
            let crawl = (actor.input.throttle - 0.25).abs() < 1e-4;
            let world_contact = actor.collision.collided() && actor.collision.partner.is_none();
            let actor_contact = actor.collision.collided() && actor.collision.partner.is_some();
            if world_contact {
                a.contacts_world += 1;
                a.second_contacts += 1;
                a.contacts_by[contact_slot(touched(runtime, p))] += 1;
                for (index, target) in runtime.scenery.iter().enumerate() {
                    let m = 200.0;
                    if p.x >= target.min.x - m
                        && p.x <= target.max.x + m
                        && p.z >= target.min.z - m
                        && p.z <= target.max.z + m
                        && p.y + 1000.0 >= target.min.y
                        && p.y - 100.0 <= target.max.y
                    {
                        *a.touched_ids.entry(index).or_default() += 1;
                    }
                }
            }
            if actor_contact {
                a.contacts_actor += 1;
            }
            if crawl {
                a.crawl_ticks += 1;
                a.second_crawl += 1;
            }
            // Commanded and able, as R8's instrument counts it: half
            // throttle or more with the reactor running and not destroyed
            // (a parked, starting or dead actor is not stalled).
            let able = actor.mech.power.state == mercs_sim::movement::power::RUNNING
                && !actor.mech.destroyed;
            a.second_throttle_min =
                a.second_throttle_min
                    .min(if able { actor.input.throttle } else { 0.0 });
            if actor.rules.state == mercs_sim::ai::AiState::Attack as i16
                && a.first_attack.is_none()
            {
                a.first_attack = Some(tick);
            }
            // Its goals: each change of its working target (a nav marker
            // reached, a fight joined), with the tick.
            if a.nav.last().map(|n| n.1) != Some(actor.rules.targets.working) {
                a.nav.push((tick, actor.rules.targets.working));
            }
            // Episodes.
            match (actor.avoidance.blocking, a.episodes.last_mut()) {
                (Some(id), last) => {
                    a.avoid_ticks += 1;
                    let open = last.as_ref().is_some_and(|e| e.end.is_none());
                    if !open {
                        a.episodes.push(Episode {
                            start: tick,
                            end: None,
                            at: p,
                            kind: kind_of(runtime, id),
                            side: actor.avoidance.side,
                            speed_in: speed,
                            speed_min: speed,
                            speed_sum: 0.0,
                            ticks: 0,
                            crawl: 0,
                            contacts: 0,
                        });
                    }
                    let e = a.episodes.last_mut().expect("an open episode");
                    e.speed_min = e.speed_min.min(speed);
                    e.speed_sum += f64::from(speed);
                    e.ticks += 1;
                    e.crawl += u32::from(crawl);
                    e.contacts += u32::from(world_contact);
                }
                (None, Some(e)) if e.end.is_none() => e.end = Some(tick),
                _ => {}
            }
            let target_at = runtime
                .world
                .position(TargetHandle(actor.rules.targets.working));
            let (target_m, bearing_err) = target_at.map_or((f32::NAN, f32::NAN), |t| {
                let (dx, dz) = (t.x - p.x, t.z - p.z);
                let bearing = dx.atan2(dz).to_degrees();
                (
                    dx.hypot(dz) / 100.0,
                    mercs_sim::steering::classic_bearing_error(bearing, actor.mech.heading_degrees),
                )
            });
            if watch.contains(&at) {
                let probes: Vec<String> = trace
                    .iter()
                    .filter(|t| t.prober == mercs_sim::mission_runtime::Who::Ai(at))
                    .map(|t| {
                        let name = |h: Option<mercs_sim::steering::BlockingObject>| {
                            h.map_or("-".to_string(), |h| {
                                format!(
                                    "{}{}{}",
                                    kind_of(runtime, h.id),
                                    if h.dismissed { "~" } else { "" },
                                    h.id
                                )
                            })
                        };
                        let len = (t.to.0 - t.from.0).hypot(t.to.1 - t.from.1) / 100.0;
                        format!("{:.0}m:{}>{}", len, name(t.level), name(t.handed))
                    })
                    .collect();
                let _ = writeln!(
                    ticks,
                    "{at}\t{tick}\t{:.2}\t{:.2}\t{:.2}\t{speed:.2}\t{:.3}\t{:.3}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0,
                    actor.input.throttle,
                    actor.input.turn,
                    actor.mech.heading_degrees,
                    actor
                        .avoidance
                        .blocking
                        .map_or("-".to_string(), |id| format!(
                            "{}{id}",
                            kind_of(runtime, id)
                        )),
                    actor.avoidance.side,
                    actor.avoidance.next_refresh_tick,
                    u8::from(world_contact),
                    actor.rules.state,
                    actor.manoeuvre.current,
                    probes.join(" ")
                );
                // R15: on its feet in a gap narrower than it turns in (the
                // rule's own test at where it stands): bet3's alley ticks.
                if actor.mech.supported && !actor.input.jump && !actor.mech.destroyed {
                    let boxes = mercs_sim::spawn_beside::boxes(runtime);
                    if mercs_sim::jump_landing::narrow(runtime, &boxes, &actor.mech, (p.x, p.z)) {
                        *narrow_ticks.entry(at).or_default() += 1;
                    }
                }
                // R12's follow-up: in the air, the jets latched and where the
                // forward jet would drop it (and what the rule latches).
                if !actor.mech.supported || actor.input.jump {
                    use mercs_sim::movement::JumpDirection as D;
                    let boxes = mercs_sim::spawn_beside::boxes(runtime);
                    let down: Vec<String> = [Some(D::Forward), None, Some(D::Backward)]
                        .iter()
                        .map(|jets| {
                            let at_ground =
                                mercs_sim::jump_landing::landing_point(runtime, &boxes, at, *jets);
                            format!(
                                "{jets:?} {:?} narrow {:?}",
                                at_ground.map(|(x, z)| (x / 100.0, z / 100.0)),
                                at_ground.map(|p| mercs_sim::jump_landing::narrow(
                                    runtime,
                                    &boxes,
                                    &actor.mech,
                                    p
                                ))
                            )
                        })
                        .collect();
                    let _ = writeln!(
                        ticks,
                        "#jump\t{at}\t{tick}\tsupported {}\tjump {}\tjets {:?}\tcomes down {}\topen latches {:?}",
                        actor.mech.supported,
                        actor.input.jump,
                        actor.input.jump_direction.selected_direction(),
                        down.join(" | "),
                        mercs_sim::jump_landing::steer(
                            runtime,
                            mercs_sim::jump_landing::JumpLanding::Open,
                            at,
                            mercs_sim::movement::JumpDirection::Forward
                        )
                    );
                }
            }
            if tick % 181 == 0 {
                a.speeds.push(speed);
                let moved = a
                    .track
                    .last()
                    .map_or(f32::INFINITY, |(_, q)| (p.x - q.x).hypot(p.z - q.z) / 100.0);
                if a.second_throttle_min >= 0.5 && a.second_throttle_min < f32::MAX {
                    a.commanded_seconds += 1;
                    if moved < 3.0 {
                        a.stalled_seconds += 1;
                    }
                }
                // Walking away from its working target: velocity more than
                // 90 degrees off the bearing to it, moving, and the target
                // more than 50 m off. A turn-back is a run of two seconds
                // or more of it.
                let (vx, vz) = (actor.mech.motion_x.velocity, actor.mech.motion_z.velocity);
                let away = target_at.is_some_and(|t| {
                    let (dx, dz) = (t.x - p.x, t.z - p.z);
                    speed > 1.0 && dx.hypot(dz) > 5_000.0 && vx * dx + vz * dz < 0.0
                });
                if away {
                    a.away_seconds += 1;
                    a.away_run += 1;
                    if a.away_run == 2 {
                        a.turn_backs += 1;
                    }
                } else {
                    a.away_run = 0;
                }
                let _ = writeln!(
                    seconds,
                    "{at}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{speed:.2}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{}\t{target_m:.0}\t{bearing_err:.0}",
                    a.name,
                    tick / 181,
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0,
                    if a.second_throttle_min == f32::MAX {
                        0.0
                    } else {
                        a.second_throttle_min
                    },
                    actor.rules.state,
                    actor.manoeuvre.current,
                    actor
                        .avoidance
                        .blocking
                        .map_or("-", |id| kind_of(runtime, id)),
                    actor.avoidance.side,
                    a.second_crawl,
                    a.second_contacts
                );
                a.track.push((tick, p));
                a.second_throttle_min = f32::MAX;
                a.second_contacts = 0;
                a.second_crawl = 0;
            }
        }
    }
    let mut summary = String::new();
    if let Some(playback) = &client.flight_playback {
        let _ = writeln!(
            summary,
            "R10 {scene}: replayed to tick {} of {}; {} checkpoints matched, drifted at {:?}",
            client.runtime.tick, playback.flight.end_tick, playback.matched, playback.diverged_at
        );
    }
    let _ = writeln!(
        summary,
        "R10 {scene}: the recording ends at tick {recorded_end}; run to {end} (past its end the player idle); steering {}: {}",
        r10_rule_name(&client.runtime),
        r10_counts(&client.runtime)
    );
    let mut totals = [0u64; 8];
    for (at, a) in actors.iter().enumerate() {
        let walked: f32 = a
            .track
            .windows(2)
            .map(|w| (w[1].1.x - w[0].1.x).hypot(w[1].1.z - w[0].1.z))
            .sum::<f32>()
            / 100.0;
        let mut sorted = a.speeds.clone();
        sorted.sort_by(f32::total_cmp);
        let cruise = sorted
            .get(sorted.len().saturating_sub(1) * 9 / 10)
            .copied()
            .unwrap_or(0.0);
        let closed: Vec<&Episode> = a.episodes.iter().collect();
        let mean_in = {
            let (s, n) = closed
                .iter()
                .fold((0.0f64, 0u32), |(s, n), e| (s + e.speed_sum, n + e.ticks));
            if n == 0 {
                0.0
            } else {
                (s / f64::from(n)) as f32
            }
        };
        let kinds: Vec<String> = a
            .probes_by_kind
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        let _ = writeln!(
            summary,
            "R10 {scene} AI {at} '{}' {} class {} group {}{}: walked {walked:.0} m, cruise {cruise:.1} m/s; avoiding {:.1} s in {} episodes (mean speed {mean_in:.1} m/s), crawl {:.1} s; stalled {} of {} commanded s; world contacts {} (box {}, surface {}, relief {}, open {}), actor contacts {}; away from its target {} s in {} turn-backs; probes {} (level walkable stops {}, replaced {}; blocked by {}); working targets (s, handle) {}; first attack {:?}",
            a.name,
            a.chassis,
            a.class,
            a.group,
            if a.lancemate { " (lancemate)" } else { "" },
            a.avoid_ticks as f32 / 181.0,
            a.episodes.len(),
            a.crawl_ticks as f32 / 181.0,
            a.stalled_seconds,
            a.commanded_seconds,
            a.contacts_world,
            a.contacts_by[0],
            a.contacts_by[1],
            a.contacts_by[2],
            a.contacts_by[3],
            a.contacts_actor,
            a.away_seconds,
            a.turn_backs,
            a.probes,
            a.probes_level_dismissed,
            a.probes_replaced,
            kinds.join(", "),
            a.nav
                .iter()
                .map(|(t, c)| format!("({:.1}, {c:#06x})", *t as f32 / 181.0))
                .collect::<Vec<_>>()
                .join(" "),
            a.first_attack.map(|t| t / 181)
        );
        let mut touched: Vec<(&usize, &u32)> = a.touched_ids.iter().collect();
        touched.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        for (index, n) in touched.into_iter().take(6) {
            let t = &client.runtime.scenery[*index];
            let steepest = t.polygons.map_or(f32::NAN, |range| {
                let last = a.track.last().map_or(t.min, |(_, q)| *q);
                client.runtime.scenery_polygons
                    [range.start as usize..(range.start + range.count) as usize]
                    .iter()
                    .filter(|tri| {
                        tri.iter()
                            .any(|c| (c.x - last.x).hypot(c.z - last.z) < 1500.0)
                    })
                    .map(|tri| winding(tri).y.abs().clamp(0.0, 1.0).acos().to_degrees())
                    .fold(0.0f32, f32::max)
            });
            let _ = writeln!(
                summary,
                "R10 {scene} AI {at}   touched {n} ticks by scenery {index} ({}{}): ({:.1}, {:.1}, {:.1})..({:.1}, {:.1}, {:.1}) m; steepest face within 15 m of its end {steepest:.1} deg",
                kind_of(&client.runtime, SCENERY_TARGET_BASE + *index as u32),
                if t.contributes_support {
                    ", support"
                } else {
                    ""
                },
                t.min.x / 100.0,
                t.min.y / 100.0,
                t.min.z / 100.0,
                t.max.x / 100.0,
                t.max.y / 100.0,
                t.max.z / 100.0
            );
        }
        for e in a.episodes.iter().filter(|e| e.ticks >= 90) {
            let _ = writeln!(
                summary,
                "R10 {scene} AI {at}   avoid {:.1}-{} s at ({:.0}, {:.0}, {:.0}) m, {} side {}: speed in {:.1}, min {:.1}, mean {:.1} m/s; crawl {:.1} s; contacts {}",
                e.start as f32 / 181.0,
                e.end
                    .map_or("end".to_string(), |t| format!("{:.1}", t as f32 / 181.0)),
                e.at.x / 100.0,
                e.at.y / 100.0,
                e.at.z / 100.0,
                e.kind,
                e.side,
                e.speed_in,
                e.speed_min,
                e.speed_sum / f64::from(e.ticks.max(1)),
                e.crawl as f32 / 181.0,
                e.contacts
            );
        }
        totals[0] += u64::from(a.avoid_ticks);
        totals[1] += u64::from(a.crawl_ticks);
        totals[2] += u64::from(a.stalled_seconds);
        totals[3] += u64::from(a.contacts_world);
        totals[4] += u64::from(a.contacts_by[0]);
        totals[5] += u64::from(a.turn_backs);
        totals[6] += u64::from(a.away_seconds);
        totals[7] += a.episodes.len() as u64;
    }
    // Around each watched actor where it ends: its own volume and every
    // scenery box or sphere within its sphere and 5 m more, in plan.
    for &at in &watch {
        let Some(actor) = client.runtime.ai.get(at) else {
            continue;
        };
        let p = actor.mech.position;
        let volume = client
            .runtime
            .actor_volumes
            .get(actor.actor_index)
            .copied()
            .flatten();
        let reach = volume.map_or(1000.0, |v| v.sphere_radius) + 500.0;
        let _ = writeln!(
            summary,
            "R10 {scene} AI {at} ends at ({:.1}, {:.1}, {:.1}) m heading {:.1}; volume {:?}",
            p.x / 100.0,
            p.y / 100.0,
            p.z / 100.0,
            actor.mech.heading_degrees,
            volume
        );
        for (index, t) in client.runtime.scenery.iter().enumerate() {
            let dx = (t.min.x - p.x).max(p.x - t.max.x).max(0.0);
            let dz = (t.min.z - p.z).max(p.z - t.max.z).max(0.0);
            let plan = dx.hypot(dz);
            let sphere = ((t.sphere_centre.x - p.x).hypot(t.sphere_centre.z - p.z)
                - t.sphere_radius)
                .max(0.0);
            if plan > reach || p.y > t.max.y + 200.0 || p.y + 1500.0 < t.min.y {
                continue;
            }
            let _ = writeln!(
                summary,
                "R10 {scene} AI {at}   near scenery {index} ({}): box {:.1} m off in plan, sphere {:.1} m off (radius {:.1}); ({:.1}, {:.1}, {:.1})..({:.1}, {:.1}, {:.1}) m",
                kind_of(&client.runtime, SCENERY_TARGET_BASE + index as u32),
                plan / 100.0,
                sphere / 100.0,
                t.sphere_radius / 100.0,
                t.min.x / 100.0,
                t.min.y / 100.0,
                t.min.z / 100.0,
                t.max.x / 100.0,
                t.max.y / 100.0,
                t.max.z / 100.0
            );
        }
    }
    let _ = writeln!(
        summary,
        "R10 {scene} totals: avoiding {:.1} s in {} episodes, crawl {:.1} s, stalled {} s, world contacts {} ({} at a box), away {} s in {} turn-backs",
        totals[0] as f32 / 181.0,
        totals[7],
        totals[1] as f32 / 181.0,
        totals[2],
        totals[3],
        totals[4],
        totals[6],
        totals[5]
    );
    let cost = mercs_sim::jump_landing::stats::take();
    let _ = writeln!(
        summary,
        "R12 {scene} jump rule cost ({:?}): AI-ticks with the jets held {jet_ticks}; steer calls {}; unforecast {}; forecasts {}; forecast steps {}; boxes listed {}; boxes near {}; steer {:.1} ms of the steps' {:.1} ms; verdicts {:#018x}; turned {:?}",
        client.runtime.jump_landing,
        cost.calls,
        cost.unforecast,
        cost.forecasts,
        cost.steps,
        cost.boxes,
        cost.near,
        cost.nanos as f64 / 1e6,
        step_nanos as f64 / 1e6,
        cost.verdict_hash,
        cost.turned,
    );
    let _ = writeln!(
        summary,
        "R15 {scene} jump rule rays {} over {} boxes; shadowed writes {}; differed from the forecast {} {:?}; watched ticks on its feet in a gap narrower than it turns in {narrow_ticks:?}",
        cost.rays,
        cost.ray_boxes,
        cost.shadowed,
        cost.differed.len(),
        cost.differed,
    );
    print!("{summary}");
    if let Some(out) = &out {
        std::fs::write(out.join("summary.txt"), &summary).expect("summary");
        std::fs::write(out.join("seconds.tsv"), &seconds).expect("seconds");
        if !watch.is_empty() {
            std::fs::write(out.join("ticks.tsv"), &ticks).expect("ticks");
        }
    }
}

/// MERCS_R10_STEER against the recording's rule (a trial).
fn r10_trial_rule(runtime: &mut MissionRuntime, scene: &str) {
    use mercs_sim::mission_runtime::steer_round::{AiSteering, ObstacleSide};
    // R11: MERCS_R10_SIDE=centre|clear sets the recovered pass's side, as
    // Classic's correction takes it (a trial, as the steering's).
    match std::env::var("MERCS_R10_SIDE").as_deref() {
        Ok("clear") => runtime.relief_ai.obstacle_side = ObstacleSide::Clear,
        Ok("centre") => runtime.relief_ai.obstacle_side = ObstacleSide::Centre,
        _ => {}
    }
    if std::env::var("MERCS_R10_SIDE").is_ok() {
        println!(
            "R11 {scene}: the side set against the recording's (a trial): {:?}",
            runtime.relief_ai.obstacle_side
        );
    }
    // R11: MERCS_R10_HOLD=held and MERCS_R10_REACH=past give the recovered
    // pass R10's held course and its probe past the actor's size (trials).
    if std::env::var("MERCS_R10_HOLD").is_ok_and(|v| v == "held") {
        runtime.relief_ai.hold = mercs_sim::mission_runtime::steer_round::AiHold::Held;
        println!("R11 {scene}: the course held while the goal is blocked (a trial)");
    }
    if std::env::var("MERCS_R10_REACH").is_ok_and(|v| v == "past") {
        runtime.relief_ai.reach = mercs_sim::mission_runtime::steer_round::AiReach::PastSize;
        println!("R11 {scene}: probes past the actor's size (a trial)");
    }
    if std::env::var("MERCS_R10_REACH").is_ok_and(|v| v == "short") {
        runtime.relief_ai.reach =
            mercs_sim::mission_runtime::steer_round::AiReach::PastSizeWhereShort;
        println!("R11 {scene}: probes past the actor's size where short of it (a trial)");
    }
    // R11: MERCS_R10_PLACEMENT=beside starts an actor authored inside a
    // building beside it, as Enhanced's start does (a trial).
    if std::env::var("MERCS_R10_PLACEMENT").is_ok_and(|v| v == "beside") {
        runtime.spawn_placement = mercs_sim::spawn_beside::SpawnPlacement::Beside;
        println!("R11 {scene}: starts beside their buildings (a trial)");
    }
    // R12: MERCS_R10_PLACEMENT=clear starts an actor inside any geometry
    // clear of it, and one inside a building out in the road (a trial).
    if std::env::var("MERCS_R10_PLACEMENT").is_ok_and(|v| v == "clear") {
        runtime.spawn_placement = mercs_sim::spawn_beside::SpawnPlacement::Beside;
        runtime.spawn_clear = mercs_sim::spawn_clear::SpawnClear::Geometry;
        println!("R12 {scene}: starts clear of any geometry (a trial)");
    }
    // R12's follow-up: MERCS_R10_JUMP=open keeps an AI jump out of a gap it
    // cannot turn in, anywhere gives both builds' push (trials).
    // R15: probe gives the cheap test; MERCS_R10_JUMP_SHADOW=1 asks the
    // forecast of every write the probe answers and counts where they
    // differ (the probe's latched).
    match std::env::var("MERCS_R10_JUMP").as_deref() {
        Ok("open") => runtime.jump_landing = mercs_sim::jump_landing::JumpLanding::Open,
        Ok("probe") => runtime.jump_landing = mercs_sim::jump_landing::JumpLanding::Probed,
        Ok("anywhere") => runtime.jump_landing = mercs_sim::jump_landing::JumpLanding::Anywhere,
        _ => {}
    }
    mercs_sim::jump_landing::stats::set_shadow(
        std::env::var("MERCS_R10_JUMP_SHADOW").is_ok_and(|v| v == "1"),
    );
    if std::env::var("MERCS_R10_JUMP").is_ok() {
        println!(
            "R12 {scene}: AI jump landing {:?} (a trial)",
            runtime.jump_landing
        );
    }
    // R15: MERCS_R10_TANK_DRIVE=ordered puts bet2's friendly tank on its
    // way as its orders send it, MERCS_R10_TANK=doubled doubles its armour
    // (trials, over a recording made before RULE 66).
    use mercs_sim::bet2_tank::{TankArmour, TankDrive};
    let drive = if std::env::var("MERCS_R10_TANK_DRIVE").is_ok_and(|v| v == "ordered") {
        TankDrive::Ordered
    } else {
        TankDrive::Held
    };
    let armour = match std::env::var("MERCS_R10_TANK").as_deref() {
        Ok("doubled") => TankArmour::Times(2),
        Ok(n) => n.parse().map_or(TankArmour::AsAuthored, TankArmour::Times),
        Err(_) => TankArmour::AsAuthored,
    };
    if drive == TankDrive::Ordered || armour != TankArmour::AsAuthored {
        let doubled = mercs_sim::bet2_tank::apply(runtime, scene, armour, drive);
        println!(
            "R15 {scene}: tank drive {drive:?} (group {:?}), armour doubled for {doubled:?} (trials)",
            runtime.tank_drive_group
        );
    }
    // R13: MERCS_R10_CRAFT=after flies the craft under RULE 63's three
    // rules (the climb rate, the waiting circle, the prompt refresh), a
    // trial against the recording's.
    if std::env::var("MERCS_R10_CRAFT").is_ok_and(|v| v == "after") {
        runtime.craft_climb = mercs_sim::craft_climb::CraftClimb::AtItsRate;
        runtime.craft_patrol = mercs_sim::craft_patrol::CraftPatrol::Circle;
        runtime.craft_course = mercs_sim::craft_course::CraftCourse::Prompt;
        println!("R13 {scene}: the flying craft under RULE 63's rules (a trial)");
    }
    match std::env::var("MERCS_R10_STEER").as_deref() {
        Ok("round") => runtime.relief_ai.steering = AiSteering::Round,
        Ok("recovered") => runtime.relief_ai.steering = AiSteering::Recovered,
        _ => return,
    }
    println!("R10 {scene}: the steering set against the recording's (a trial)");
}

fn r10_rule_name(runtime: &MissionRuntime) -> &'static str {
    use mercs_sim::mission_runtime::steer_round::AiSteering;
    match runtime.relief_ai.steering {
        AiSteering::Recovered => "recovered",
        AiSteering::Round => "round",
    }
}

/// The rule's decisions, counted.
fn r10_counts(runtime: &MissionRuntime) -> String {
    let c = &runtime.relief_ai.steer_counts;
    format!(
        "passes {}, sides by the clear diagonal {} and away from the centre {} ({} differ from the recovered side), crawls kept {} and lifted {}, hand-backs held on course {} and let through {}",
        c.passes.get(),
        c.sides_by_clear.get(),
        c.sides_away.get(),
        c.sides_changed.get(),
        c.crawls_kept.get(),
        c.crawls_lifted.get(),
        c.holds.get(),
        c.hand_backs.get()
    )
}
