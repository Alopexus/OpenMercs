//! **A recorded flight's burning wrecks' pops, measured and framed** (lane
//! wr7 pops, ADR 0254; a diagnostic, ignored: it needs the archive, a flight
//! and, for pictures, a GPU).
//!
//! `a_recorded_flights_wreck_pops`: the flight `MERCS_STILL_FLIGHT` names is
//! replayed as `--replay` flies it, headless, to tick `MERCS_POPS_TO`
//! (default 16000), and each wreck's pops are printed against its thrown
//! parts: for every new pop card (effect 3 within a burning wreck's reach)
//! the tick, the seconds since the wreck ignited, the card's place and its
//! height over the ground under it, the parts still flying (how many, how
//! far from the wreck, how high), where the picture now draws it and the
//! blast the client drew. A line a second per wreck carries the parts. At
//! the end a summary a wreck.
//!
//! With `MERCS_RENDER_OUT` and `MERCS_STILL_TICK` the first wreck to ignite
//! at or after that tick is framed from the side (`MERCS_STILL_BACK` metres,
//! default 40), the same camera every frame, and from the cockpit as the
//! flight sat, at `MERCS_STILL_AFTER` seconds after its death (default
//! `0,0.5,1,2,4,7`): `<name>-side-<n>.png`, `<name>-seat-<n>.png`. The lever
//! `MERCS_WRECK_POPS` shows in the pictures.

use std::collections::BTreeMap;

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::{Placement, ViewMode};
use mercs_render::math::Vec3;

use super::helicopter_review::Pictures;
use crate::debris::pops;

const STEPS_PER_SECOND: f32 = 181.0;

fn number(name: &str) -> Option<f32> {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok())
}

#[derive(Default)]
struct Tally {
    since: i32,
    pops: u32,
    while_flying: u32,
    height_sum: f64,
    height_max: f64,
    last_flying: i32,
    far_max: f32,
    pop_last: i32,
}

#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ and a flight in MERCS_STILL_FLIGHT"]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::map_entry,
    clippy::too_many_lines
)]
fn a_recorded_flights_wreck_pops() {
    let (Ok(file), Ok(prj)) = (
        std::env::var("MERCS_STILL_FLIGHT"),
        std::env::var("MERCS_PRJ"),
    ) else {
        println!("no MERCS_STILL_FLIGHT and MERCS_PRJ: nothing to replay");
        return;
    };
    let bytes = std::fs::read(&prj).expect("the archive reads");
    let name = std::env::var("MERCS_STILL_NAME").unwrap_or_else(|_| "pops".to_owned());
    let to = number("MERCS_POPS_TO").map_or(16_000, |t| t as i32);
    let from = number("MERCS_STILL_TICK").map(|t| t as i32);
    let after: Vec<f32> = std::env::var("MERCS_STILL_AFTER")
        .unwrap_or_else(|_| "0,0.5,1,2,4,7".to_owned())
        .split(',')
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    let back = number("MERCS_STILL_BACK").unwrap_or(40.0) * 100.0;
    let flight =
        crate::flight_record::Flight::load(std::path::Path::new(&file)).expect("the flight loads");
    let sound = crate::audio::SoundHost::null(&bytes);
    let mut built =
        crate::replay_mission(&bytes, &prj, flight, sound).expect("the flight's mission builds");
    let client = &mut built.client;
    let idle = ActionState::default();
    let mut pictures = if std::env::var("MERCS_RENDER_OUT").is_ok() && from.is_some() {
        Some(Pictures::new(client).expect("the pictures open"))
    } else {
        None
    };
    let mut wrecks: BTreeMap<Option<u32>, Tally> = BTreeMap::new();
    let mut newest = 0u32;
    // The wreck framed: its ignition tick and the ground point.
    let mut framed: Option<(i32, Vec3, Vec3)> = None;
    let mut next_picture = 0usize;
    let mut done = 0usize;
    while client.sim.runtime.tick < to {
        client.step(&idle);
        let runtime = &client.sim.runtime;
        let tick = runtime.tick;
        let ground = |x: f32, z: f32, y: f32| runtime.support.height_below(x, z, y);
        for wreck in runtime.effects.wrecks() {
            if !wrecks.contains_key(&wreck.of) {
                let p = wreck.position;
                let g = ground(p.x, p.z, p.y + 200.0);
                println!(
                    "wreck {:?} ignites tick {tick} at ({:.0}, {:.0}, {:.0}), ground {g:.0}, hips {:.0} over; parts flying within reach {}",
                    wreck.of,
                    p.x,
                    p.y,
                    p.z,
                    p.y - g,
                    pops::flying(runtime, wreck).count(),
                );
                wrecks.insert(
                    wreck.of,
                    Tally {
                        since: tick,
                        ..Tally::default()
                    },
                );
                if framed.is_none() && from.is_some_and(|f| tick >= f) {
                    let me = runtime.pilots[0].mech.position;
                    let target = Vec3::new(p.x, g + 500.0, p.z);
                    // The side of the line from the Mech to the wreck.
                    let (dx, dz) = (p.x - me.x, p.z - me.z);
                    let flat = dx.hypot(dz).max(1.0);
                    let eye = Vec3::new(p.x - dz / flat * back, g + 400.0, p.z + dx / flat * back);
                    framed = Some((tick, eye, target));
                }
            }
        }
        // A line a second per wreck, and the tally's flying clock.
        for wreck in runtime.effects.wrecks() {
            let Some(t) = wrecks.get_mut(&wreck.of) else {
                continue;
            };
            let flying: Vec<_> = pops::flying(runtime, wreck).collect();
            if !flying.is_empty() {
                t.last_flying = tick;
            }
            for part in &flying {
                t.far_max = t.far_max.max(
                    (part.position.x - wreck.position.x).hypot(part.position.z - wreck.position.z),
                );
            }
            if (tick - t.since) % 181 == 0 {
                let p = wreck.position;
                let g = ground(p.x, p.z, p.y + 200.0);
                let lows: Vec<String> = flying
                    .iter()
                    .map(|part| {
                        format!(
                            "{:.0}/{:.0}",
                            (part.position.x - p.x).hypot(part.position.z - p.z),
                            part.position.y
                                - ground(part.position.x, part.position.z, part.position.y + 200.0)
                        )
                    })
                    .collect();
                println!(
                    "  wreck {:?} +{:.0}s: burn {} left, wreck origin {:.0} over ground, {} parts flying (away/over): {}",
                    wreck.of,
                    (tick - t.since) as f32 / STEPS_PER_SECOND,
                    wreck.remaining_ticks,
                    p.y - g,
                    flying.len(),
                    lows.join(" "),
                );
            }
        }
        // The pops this step.
        let drawn = client.debris.drawn_blasts();
        for effect in runtime.effects.live() {
            if effect.generation <= newest {
                continue;
            }
            if effect.index == 3
                && let Some(wreck) = pops::wreck_of(runtime, effect, 700.0)
            {
                let p = effect.position;
                let g = ground(p.x, p.z, p.y + 200.0);
                let place = pops::place(runtime, effect, 700.0, ground);
                let flying = pops::flying(runtime, wreck).count();
                let blast = drawn.iter().find(|b| b.tick == tick && b.width == 150.0);
                let seen = tick - wrecks.get(&wreck.of).map_or(tick, |t| t.since);
                println!(
                    "pop tick {tick} (+{:.2}s) wreck {:?}: sim ({:.0}, {:.0}, {:.0}) = {:.0} over the ground; {flying} parts flying; picture {} ; drawn blast {}",
                    seen as f32 / STEPS_PER_SECOND,
                    wreck.of,
                    p.x,
                    p.y,
                    p.z,
                    p.y - g,
                    place.map_or("none".to_owned(), |(a, part)| format!(
                        "({:.0}, {:.0}, {:.0}) on a {} ({:.0} apart from the burn)",
                        a[0],
                        a[1],
                        a[2],
                        if part { "part" } else { "ground" },
                        (a[0] - f64::from(wreck.position.x))
                            .hypot(a[2] - f64::from(wreck.position.z))
                            .hypot(a[1] - f64::from(wreck.position.y))
                    )),
                    blast.map_or("none".to_owned(), |b| format!(
                        "({:.0}, {:.0}, {:.0})",
                        b.at[0], b.at[1], b.at[2]
                    )),
                );
                if let Some(t) = wrecks.get_mut(&wreck.of) {
                    t.pops += 1;
                    t.pop_last = tick;
                    if flying > 0 {
                        t.while_flying += 1;
                    }
                    let h = f64::from(p.y - g);
                    t.height_sum += h;
                    t.height_max = t.height_max.max(h);
                }
            }
        }
        if let Some(newest_card) = runtime.effects.live().map(|e| e.generation).max() {
            newest = newest.max(newest_card);
        }
        // The pictures.
        if let (Some((died, eye, target)), Some(pictures)) = (framed, pictures.as_mut()) {
            while next_picture < after.len()
                && tick >= died + (after[next_picture] * STEPS_PER_SECOND).round() as i32
            {
                let n = next_picture;
                client.review_camera = Some(Placement::at(eye, target));
                done +=
                    pictures.take_view(client, &format!("{name}-side-{n}.png"), ViewMode::Chase);
                client.review_camera = None;
                done += pictures.take(client, &format!("{name}-seat-{n}.png"));
                next_picture += 1;
            }
            if next_picture >= after.len() {
                break;
            }
        }
    }
    for (of, t) in &wrecks {
        println!(
            "summary wreck {of:?}: ignited tick {}, {} pops ({} while parts flew), pop height over the ground mean {:.0} max {:.0}, parts flew until +{:.2}s, farthest {:.0} from the wreck, last pop +{:.2}s",
            t.since,
            t.pops,
            t.while_flying,
            if t.pops > 0 {
                t.height_sum / f64::from(t.pops)
            } else {
                0.0
            },
            t.height_max,
            (t.last_flying - t.since).max(0) as f32 / STEPS_PER_SECOND,
            t.far_max,
            (t.pop_last - t.since).max(0) as f32 / STEPS_PER_SECOND,
        );
    }
    println!(
        "pops review: {} wrecks, {done} pictures written",
        wrecks.len()
    );
}
