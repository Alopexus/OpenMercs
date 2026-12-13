//! **A recorded flight's impact, framed** (lane wr6 gauss-strike, widened by
//! wr7 impact to any weapon's impact; a diagnostic, ignored: it needs the
//! archive, a flight and a GPU). `MERCS_STILL_WEAPON` (default 7, the Gauss;
//! 1 a medium laser, 5 an autocannon) names the weapon type whose first
//! impact at or after the tick is framed.
//!
//! `a_recorded_flights_gauss_strike`: the flight `MERCS_STILL_FLIGHT` names
//! replayed as `--replay` flies it, headless, to the step in which the Gauss
//! round of tick `MERCS_STILL_TICK` lands (the first step at or after it with
//! a Gauss impact), and the client's own hardware frames written to
//! `MERCS_RENDER_OUT` there and `MERCS_STILL_AFTER` ticks later (default
//! `0,18,45`: 0, 0.1 and 0.25 s): from the cockpit as the owner saw it
//! (`<name>-cockpit-<n>.png`), from `MERCS_STILL_BACK` metres back along the
//! round's line and a little above it (`-line-`), and from the side of it at
//! the same distance (`-side-`). The strike is the client's, so the lever
//! `MERCS_GAUSS_ECHO` shows in the pictures. `MERCS_STILL_NAME` names them.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::{Placement, ViewMode};
use mercs_render::math::Vec3;

use super::helicopter_review::Pictures;

fn number(name: &str) -> Option<f32> {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok())
}

#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ, a flight in MERCS_STILL_FLIGHT and a GPU"]
#[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
fn a_recorded_flights_gauss_strike() {
    // A diagnostic with nothing to replay passes, so the archive suites,
    // which run every ignored test, don't count it as a failure.
    let (Ok(file), Ok(prj), Some(from), Ok(_)) = (
        std::env::var("MERCS_STILL_FLIGHT"),
        std::env::var("MERCS_PRJ"),
        number("MERCS_STILL_TICK"),
        std::env::var("MERCS_RENDER_OUT"),
    ) else {
        println!("no MERCS_STILL_FLIGHT, MERCS_STILL_TICK and MERCS_RENDER_OUT: nothing to replay");
        return;
    };
    let from = from as i32;
    let weapon = number("MERCS_STILL_WEAPON").map_or(7, |w| w as i32);
    let bytes = std::fs::read(&prj).expect("the archive reads");
    let name = std::env::var("MERCS_STILL_NAME").unwrap_or_else(|_| "still".to_owned());
    let after: Vec<i32> = std::env::var("MERCS_STILL_AFTER")
        .unwrap_or_else(|_| "0,18,45".to_owned())
        .split(',')
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    let back = number("MERCS_STILL_BACK").unwrap_or(30.0) * 100.0;
    let flight =
        crate::flight_record::Flight::load(std::path::Path::new(&file)).expect("the flight loads");
    let sound = crate::audio::SoundHost::null(&bytes);
    let mut built =
        crate::replay_mission(&bytes, &prj, flight, sound).expect("the flight's mission builds");
    let client = &mut built.client;
    let idle = ActionState::default();
    // To the step the round lands in.
    let mut landed: Option<(i32, [f32; 3], [f32; 3])> = None;
    while landed.is_none() {
        client.step(&idle);
        let tick = client.sim.runtime.tick;
        if tick < from {
            continue;
        }
        landed = client
            .sim
            .runtime
            .step_impacts
            .iter()
            .find(|i| i.weapon_type == weapon && !i.shot_down)
            .map(|i| {
                (
                    tick,
                    [i.position.x, i.position.y, i.position.z],
                    [i.direction.x, i.direction.y, i.direction.z],
                )
            });
        assert!(
            tick < from + 2_000,
            "no round of weapon type {weapon} landed after tick {from}"
        );
    }
    let (tick, at, way) = landed.expect("a round landed");
    println!("still: the round lands at tick {tick} at {at:?}, along {way:?}");
    let mut pictures = Pictures::new(client).expect("the pictures open");
    let target = Vec3::new(at[0], at[1], at[2]);
    let flat = way[0].hypot(way[2]).max(1e-6);
    let (ux, uz) = (way[0] / flat, way[2] / flat);
    let views = [
        (
            "line",
            Vec3::new(at[0] - ux * back, at[1] + 400.0, at[2] - uz * back),
        ),
        (
            "side",
            Vec3::new(at[0] - uz * back, at[1] + 400.0, at[2] + ux * back),
        ),
    ];
    let mut done = 0;
    let mut next = 0;
    while next < after.len() {
        let wanted = tick + after[next];
        while client.sim.runtime.tick < wanted {
            client.step(&idle);
        }
        let n = after[next];
        done += pictures.take(client, &format!("{name}-cockpit-{n}.png"));
        for (view, eye) in &views {
            client.review_camera = Some(Placement::at(*eye, target));
            done += pictures.take_view(client, &format!("{name}-{view}-{n}.png"), ViewMode::Chase);
            client.review_camera = None;
        }
        next += 1;
    }
    println!("still: {done} pictures written");
    assert!(done > 0, "no picture was written (a GPU?)");
}
