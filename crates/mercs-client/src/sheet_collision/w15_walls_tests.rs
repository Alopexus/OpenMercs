// W15: a recorded flight replayed with no window, as `--replay-check`
// replays it, and every actor traced against the world it collides with:
// each tick's position and velocity, the support under it, every world
// contact and the collider it met (asked again of the same query the
// runtime's sweep asks: the step from where the actor stood to where it
// integrated, lifted to its origin and lengthened by its extent), whether
// that collider belongs to a destroyed static, and every tick an actor
// rose or fell more than a metre. A measurement, printed (the owner's
// stage 9 notes: mcc1's destroyed walls still block; spa3's cave walls are
// pushed through and the AI ends on the platform above).
//
// W15_FLIGHT names the recording; W15_TICKS ends it early; W15_OUT=<folder>
// writes `player.tsv` (every tick), `ai.tsv` (every actor, four times a
// second, and every tick it rose or fell over a metre or met the world),
// `contacts.tsv` (every world contact, any actor), `scenery.json` (the
// scenery boxes and polygons and their placements) and `summary.txt`.
use super::*;
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::mission_runtime::{MissionRuntime, SCENERY_TARGET_BASE};
use std::fmt::Write as _;

/// The collider the runtime's world sweep met on this step, asked again:
/// `(index, distance, normal)`.
fn swept_collider(
    runtime: &MissionRuntime,
    from: Vector3,
    to: Vector3,
    mech: &mercs_sim::mech::MechState,
    skip_removed: bool,
) -> Option<(usize, f32, Vector3)> {
    let clearance = mech.spec.vertical_extent - mech.spec.rest_height;
    let lift = |p: Vector3| Vector3 {
        y: p.y + clearance,
        ..p
    };
    let (from, to) = (lift(from), lift(to));
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let travel = (dx * dx + dy * dy + dz * dz).sqrt();
    if travel <= 1e-7 {
        return None;
    }
    let direction = Vector3 {
        x: dx / travel,
        y: dy / travel,
        z: dz / travel,
    };
    let extension = mercs_sim::collision::classic_sweep_extension(
        direction.y,
        mech.spec.vertical_extent,
        mech.spec.collision_radius,
    );
    let reach = travel + extension;
    let end = Vector3 {
        x: from.x + direction.x * reach,
        y: from.y + direction.y * reach,
        z: from.z + direction.z * reach,
    };
    let mut nearest: Option<(usize, f32, Vector3)> = None;
    for (index, collider) in runtime.scenery.iter().enumerate() {
        if runtime.released_scenery.contains(&index)
            || (skip_removed && runtime.scenery_removed.contains(&index))
        {
            continue;
        }
        let Some(hit) = segment_hit(from, end, collider, &runtime.scenery_polygons) else {
            continue;
        };
        if nearest.is_some_and(|(_, d, _)| d <= hit.distance) {
            continue;
        }
        nearest = Some((index, hit.distance, hit.normal));
    }
    nearest
}

fn collider_kind(runtime: &MissionRuntime, index: usize) -> &'static str {
    if runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)) {
        return "relief";
    }
    match runtime.scenery.get(index) {
        Some(t) if t.polygons.is_some() && t.contributes_support => "mesh",
        Some(t) if t.polygons.is_some() => "faces",
        Some(t) if t.contributes_support => "box",
        Some(_) => "box1",
        None => "unknown",
    }
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "W15 measurement; set MERCS_PRJ and W15_FLIGHT; run alone"]
fn w15_a_recorded_flight_against_the_world() {
    let Ok(file) = std::env::var("W15_FLIGHT") else {
        println!("W15: skipped; W15_FLIGHT names a recorded flight");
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
    let end = std::env::var("W15_TICKS")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(flight.end_tick);
    let out = std::env::var("W15_OUT").ok().map(std::path::PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).expect("the output folder");
    }
    let sound = crate::audio::SoundHost::null(&bytes);
    let built = crate::replay_mission(&bytes, &path, flight, sound).expect("the replay builds");
    let mut client = built.client;
    // W15_RULE=before|recovered sets the world collision against the
    // recording's (a trial: the replay then parts from its checkpoints).
    if let Ok(rule) = std::env::var("W15_RULE") {
        client.runtime.world_collision = match rule.as_str() {
            "before" => mercs_sim::world_collision::WorldCollision::Before,
            _ => mercs_sim::world_collision::WorldCollision::Recovered,
        };
    }
    println!(
        "W15 {scene}: world collision {:?}",
        client.runtime.world_collision
    );

    // The scenery, once, with the placement each piece came from.
    if let Some(out) = &out {
        let rt = &client.runtime;
        let mut json = String::from("{\"scenery\":[\n");
        for (index, t) in rt.scenery.iter().enumerate() {
            let key = client
                .world
                .scenery_keys
                .get(index)
                .map_or(("?".to_owned(), -1), |(r, k)| (r.clone(), *k));
            let polys = t.polygons.map_or(String::new(), |range| {
                let start = range.start as usize;
                let end = start + range.count as usize;
                rt.scenery_polygons[start..end]
                    .iter()
                    .map(|p| {
                        format!(
                            "[{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0}]",
                            p[0].x, p[0].y, p[0].z, p[1].x, p[1].y, p[1].z, p[2].x, p[2].y, p[2].z
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            });
            let _ = writeln!(
                json,
                "{}{{\"i\":{index},\"kind\":\"{}\",\"res\":\"{}\",\"key\":{},\"static\":{},\"min\":[{:.0},{:.0},{:.0}],\"max\":[{:.0},{:.0},{:.0}],\"polys\":[{polys}]}}",
                if index == 0 { "" } else { "," },
                collider_kind(rt, index),
                key.0,
                key.1,
                rt.scenery_statics
                    .get(index)
                    .copied()
                    .flatten()
                    .map_or(-1, |s| i64::from(s.handle.0)),
                t.min.x,
                t.min.y,
                t.min.z,
                t.max.x,
                t.max.y,
                t.max.z
            );
        }
        json.push_str("],\"support_boxes\":[\n");
        for (n, b) in rt.support.boxes().iter().enumerate() {
            let _ = writeln!(
                json,
                "{}[{:.0},{:.0},{:.0},{:.0},{:.0}]",
                if n == 0 { "" } else { "," },
                b.min_x,
                b.max_x,
                b.min_z,
                b.max_z,
                b.top
            );
        }
        json.push_str("]}\n");
        std::fs::write(out.join("scenery.json"), json).expect("scenery.json");
    }

    let mut player = String::from(
        "tick\tx\ty\tz\tvx\tvy\tvz\tcounter\tpartner\tsupport\tcontact\tkind\tremoved\tnx\tny\tnz\tdist\n",
    );
    let mut ai = String::from("ai\tactor\ttick\tx\ty\tz\tvy\tcounter\tsupport\tevent\n");
    let mut contacts = String::from(
        "who\ttick\tx\ty\tz\tcontact\tkind\tres\tkey\tstatic\tremoved\tnx\tny\tnz\tspeed\n",
    );
    let mut summary = String::new();
    let mut prev_counter = client.runtime.pilots[0].collision.consecutive;
    let mut prev_ai: Vec<(Vector3, i32)> = client
        .runtime
        .ai
        .iter()
        .map(|a| (a.mech.position, a.collision.consecutive))
        .collect();
    let mut removed_contacts = 0u32;
    let mut world_contacts = 0u32;
    let mut lifts: Vec<String> = Vec::new();
    let idle = ActionState::default();
    // Keys copied out, since the closure above cannot borrow the client.
    let keys = client.world.scenery_keys.clone();
    let client_key = |_: &MissionRuntime, index: usize| -> (String, i64) {
        keys.get(index)
            .map_or(("?".to_owned(), -1), |(r, k)| (r.clone(), i64::from(*k)))
    };
    while client.runtime.tick < end {
        client.step(&idle);
        let rt = &client.runtime;
        let tick = rt.tick;
        let m = &rt.pilots[0].mech;
        let p = m.position;
        let counter = rt.pilots[0].collision.consecutive;
        let support = rt.support.height_at(p.x, p.z, p.y);
        let mut contact = String::from("-\t-\t-\t-\t-\t-\t-");
        if counter == prev_counter + 1 && rt.pilots[0].collision.partner.is_none() {
            world_contacts += 1;
            if let Some((index, d, n)) = swept_collider(
                rt,
                rt.pilots[0].previous_position,
                m.integrated_position,
                m,
                false,
            ) {
                let (res, key) = client_key(rt, index);
                let removed = rt.scenery_removed.contains(&index);
                removed_contacts += u32::from(removed);
                contact = format!(
                    "{index}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{d:.0}",
                    collider_kind(rt, index),
                    removed,
                    n.x,
                    n.y,
                    n.z
                );
                let _ = writeln!(
                    contacts,
                    "player\t{tick}\t{:.0}\t{:.0}\t{:.0}\t{index}\t{}\t{res}\t{key}\t{}\t{removed}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                    p.x,
                    p.y,
                    p.z,
                    collider_kind(rt, index),
                    rt.scenery_statics
                        .get(index)
                        .copied()
                        .flatten()
                        .map_or(-1, |s| i64::from(s.handle.0)),
                    n.x,
                    n.y,
                    n.z,
                    m.motion_x.velocity.hypot(m.motion_z.velocity)
                );
            }
        }
        prev_counter = counter;
        let _ = writeln!(
            player,
            "{tick}\t{:.1}\t{:.1}\t{:.1}\t{:.3}\t{:.3}\t{:.3}\t{counter}\t{}\t{support:.0}\t{contact}",
            p.x,
            p.y,
            p.z,
            m.motion_x.velocity,
            m.motion_y.velocity,
            m.motion_z.velocity,
            rt.pilots[0].collision.partner.map_or(-1, |v| v as i64),
        );
        for (slot, actor) in rt.ai.iter().enumerate() {
            let q = actor.mech.position;
            let (before, before_counter) = prev_ai[slot];
            let dy = q.y - before.y;
            let c = actor.collision.consecutive;
            let support = rt.support.height_at(q.x, q.z, q.y);
            let mut event = String::new();
            if dy.abs() > 100.0 {
                let _ = write!(event, "dy {dy:.0} ");
                lifts.push(format!(
                    "AI {slot} (actor {}) tick {tick}: y {:.0} -> {:.0} at ({:.0}, {:.0}), support {support:.0}",
                    actor.actor_index, before.y, q.y, q.x, q.z
                ));
            }
            if c == before_counter + 1 && actor.collision.partner.is_none() {
                if let Some((index, _, n)) = swept_collider(
                    rt,
                    actor.previous_position,
                    actor.mech.integrated_position,
                    &actor.mech,
                    false,
                ) {
                    let (res, key) = client_key(rt, index);
                    let removed = rt.scenery_removed.contains(&index);
                    let _ = write!(event, "world {index} {}", collider_kind(rt, index));
                    let _ = writeln!(
                        contacts,
                        "ai{slot}\t{tick}\t{:.0}\t{:.0}\t{:.0}\t{index}\t{}\t{res}\t{key}\t{}\t{removed}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                        q.x,
                        q.y,
                        q.z,
                        collider_kind(rt, index),
                        rt.scenery_statics
                            .get(index)
                            .copied()
                            .flatten()
                            .map_or(-1, |s| i64::from(s.handle.0)),
                        n.x,
                        n.y,
                        n.z,
                        actor
                            .mech
                            .motion_x
                            .velocity
                            .hypot(actor.mech.motion_z.velocity)
                    );
                }
            }
            if tick % 45 == 0 || !event.is_empty() {
                let _ = writeln!(
                    ai,
                    "{slot}\t{}\t{tick}\t{:.0}\t{:.0}\t{:.0}\t{:.3}\t{c}\t{support:.0}\t{event}",
                    actor.actor_index, q.x, q.y, q.z, actor.mech.motion_y.velocity
                );
            }
            prev_ai[slot] = (q, c);
        }
    }
    let _ = writeln!(
        summary,
        "W15 {scene}: {} ticks; player world contacts {world_contacts}, {removed_contacts} of them against a destroyed static's collider; {} statics behind scenery (scenery removed {})",
        client.runtime.tick,
        client
            .runtime
            .scenery_statics
            .iter()
            .flatten()
            .map(|s| s.handle.0)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        client.runtime.scenery_removed.len()
    );
    for line in &lifts {
        let _ = writeln!(summary, "{line}");
    }
    print!("{summary}");
    if let Some(out) = &out {
        std::fs::write(out.join("player.tsv"), player).expect("player.tsv");
        std::fs::write(out.join("ai.tsv"), ai).expect("ai.tsv");
        std::fs::write(out.join("contacts.tsv"), contacts).expect("contacts.tsv");
        std::fs::write(out.join("summary.txt"), summary).expect("summary.txt");
    }
    let _ = SCENERY_TARGET_BASE;
}
