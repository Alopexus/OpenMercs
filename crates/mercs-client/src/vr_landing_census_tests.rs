//! **What the simulation does tick by tick round a landing** (B6, the
//! owner's flight note of 2026-10-14: "single bad frame-time upon landing
//! after a long distance jump with the jump jets"). His recorded flight is
//! replayed to just before the landing his trace shows, then stepped a tick
//! at a time, and each tick's work is counted, never timed: the relief's
//! tiles built and ensured and their triangles, the scenery's targets and
//! polygons, the shots and the effects. Archive-backed and ignored: run it
//! with `MERCS_PRJ`, the flight's own environment (its `launch.json`), and
//! `MERCS_B6_FLIGHT=<flight.json>` `MERCS_B6_TICKS=<from>,<to>`.

use mercs_app::runner::Simulation;

/// **The census round the landing**, printed a line a tick.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ and the owner's recorded flight; set MERCS_PRJ, MERCS_B6_FLIGHT and MERCS_B6_TICKS"]
fn the_ticks_round_a_landing_are_counted() {
    // An instrument for one recorded flight, not a check: the archive suite
    // runs every ignored test, and with no flight named there is nothing to
    // count.
    let Ok(file) = std::env::var("MERCS_B6_FLIGHT") else {
        eprintln!("landing census: MERCS_B6_FLIGHT names no flight; nothing counted");
        return;
    };
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    let ticks: Vec<i32> = std::env::var("MERCS_B6_TICKS")
        .expect("MERCS_B6_TICKS names <from>,<to>")
        .split(',')
        .map(|t| t.trim().parse().expect("a tick"))
        .collect();
    let (from, to) = (ticks[0], ticks[1]);
    let flight = crate::flight_record::Flight::load(std::path::Path::new(&file)).expect("it reads");
    let sound = crate::audio::SoundHost::null(&bytes);
    let mut built = crate::replay_mission(&bytes, &path, flight, sound).expect("it builds");
    let client = &mut built.client;
    let idle = mercs_app::input::ActionState::default();
    while client.runtime.tick < from {
        client.step(&idle);
    }
    let census = |client: &crate::Client| {
        let r = &client.runtime;
        let (built, ensured, targets, triangles) = r.relief_census().unwrap_or_default();
        [
            built,
            ensured,
            targets,
            triangles,
            r.scenery.len(),
            r.scenery_polygons.len(),
            r.projectiles.iter().count(),
            r.effects.live().count(),
        ]
    };
    let mut last = census(client);
    println!(
        "b6 landing census: from tick {from}: relief built {}, ensured {}, targets {}, triangles {}; scenery {} targets, {} polygons",
        last[0], last[1], last[2], last[3], last[4], last[5]
    );
    let mut was_supported = client.runtime.pilots[0].mech.supported;
    while client.runtime.tick < to {
        client.step(&idle);
        let now = census(client);
        let mech = &client.runtime.pilots[0].mech;
        let landed = mech.supported && !was_supported;
        was_supported = mech.supported;
        let delta: Vec<i64> = now
            .iter()
            .zip(&last)
            .map(|(a, b)| i64::try_from(*a).unwrap_or(0) - i64::try_from(*b).unwrap_or(0))
            .collect();
        println!(
            "b6 landing census: tick {:>6} y {:8.1} supported {} {}| relief built {:+4} ensured {:+4} targets {:+4} triangles {:+6} | scenery {:+4} polygons {:+6} | shots {:3} effects {:3}",
            client.runtime.tick,
            mech.position.y,
            u8::from(mech.supported),
            if landed { "LANDED " } else { "" },
            delta[0],
            delta[1],
            delta[2],
            delta[3],
            delta[4],
            delta[5],
            now[6],
            now[7]
        );
        last = now;
    }
    let playback = client.flight_playback.as_ref().expect("a replay");
    println!(
        "b6 landing census: the replay {} ({} checkpoints matched)",
        playback
            .diverged_at
            .map_or_else(|| "matched".to_owned(), |t| format!("diverged at tick {t}")),
        playback.matched
    );
}
