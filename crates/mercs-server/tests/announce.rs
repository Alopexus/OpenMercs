//! **An objective's announcement, heard once or twice** (the fleet brief's
//! small item, "an objective announcement could be heard twice (never
//! seen)"; ADR 0117's *Not taken*). The server tells a pilot every line
//! spoken to him that no computer line made (`told::cues_of`'s
//! `Cue::Spoken`: an objective's announcement), and his client speaks its
//! prediction's own spoken lines (`told::own_spoken`), whose sandbox runs
//! the mission's objectives too. An announcement both made was heard
//! twice; the prediction now keeps only its own computer lines' (ADR 0117,
//! amended).
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test announce -- --ignored --test-threads=1 --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::Cue;
use mercs_netclient::predict::{Predictor, Smoothing, motion_of};
use mercs_netclient::told;
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::mission::MISSION_SECOND_TICKS;

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

/// The match on `bet1scn1` for one pilot, as `mercs-server --scene
/// bet1scn1` assembles it.
fn scene(bytes: &[u8]) -> Session {
    let settings = mercs_server::match_settings(bytes, "bet1scn1", "cat00std", Ruleset::ENHANCED)
        .expect("the configuration");
    mercs_session::net_game::assemble(bytes, &settings)
        .expect("the match assembles")
        .session
}

/// The match on MercNet map `id` for four pilots.
#[cfg(feature = "instruments")]
fn map(path: &str, bytes: &[u8], id: &str) -> Session {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), id).expect("the map");
    let settings = mercs_server::match_settings(bytes, &map.scene(), "cat00std", Ruleset::ENHANCED)
        .expect("the configuration");
    let seats =
        mercs_server::map_seats(bytes, &map, 4, &["cat00std".to_owned()]).expect("the seats");
    mercs_session::net_game::assemble_match(bytes, &settings, &map, &seats, &[])
        .expect("the match assembles")
        .session
}

/// **What could be announced, by map**: the player's star's deadline and
/// its objectives' kinds and deadlines, on `bet1scn1` and every MercNet
/// map. Printed for the census; it asserts only that each assembles.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_announcements_each_map_could_make() {
    let (path, bytes) = archive();
    let mut sessions = vec![("bet1scn1".to_owned(), scene(&bytes))];
    for id in [
        "BAS1", "BAS2", "BAS3", "BAS4", "FAL1", "FRE1", "FRE2", "FRE3", "FRE5", "FRE7", "FRE8",
        "FREA", "FREB",
    ] {
        sessions.push((id.to_owned(), map(&path, &bytes, id)));
    }
    for (id, session) in &sessions {
        let mission = &session.runtime.mission;
        let Some(star) = mission.player_star() else {
            println!("{id}: no player's star");
            continue;
        };
        let spec = &mission.spec.stars[star];
        let objectives: Vec<String> = spec
            .objectives
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let sound = session.runtime.objective_sounds[star]
                    .get(i)
                    .copied()
                    .unwrap_or((-1, -1));
                format!(
                    "{i}: kind {:#x} deadline {} s sounds {sound:?}",
                    o.kind_mask, o.deadline_seconds
                )
            })
            .collect();
        println!(
            "{id}: player's star {star} (group {}), deadline {} s, star sounds {:?}, {} objective(s): {objectives:?}",
            spec.group_index,
            spec.deadline_seconds,
            session.runtime.star_sounds.get(star),
            spec.objectives.len()
        );
    }
}

/// What one match heard of the announcements.
#[derive(Debug, Default)]
struct Heard {
    /// The server's announcements told him, by head and tick.
    told: Vec<(i32, i32)>,
    /// His prediction's own announcements, kept by `told::own_spoken`.
    own: Vec<(i32, i32)>,
}

/// **The player's star running out of time**, on the server and on his
/// prediction: both sessions' player star given a deadline `seconds` past
/// the mission's start, the server stepped idle and the prediction idle
/// with it, each step's told `Cue::Spoken` and the prediction's own
/// spoken lines collected for pilot 0.
fn time_out(bytes: &[u8], seconds: i32) -> Heard {
    let mut server = scene(bytes);
    let mut client = scene(bytes);
    for session in [&mut server, &mut client] {
        let star = session
            .runtime
            .mission
            .player_star()
            .expect("a player's star");
        session.runtime.mission.spec.stars[star].deadline_seconds = seconds;
        session.runtime.speech = true;
    }
    let mut world = WorldView::default();
    let idle = [ActionState::default()];
    let mut predictor = Predictor::new(client, 0, Smoothing::default());
    let start = server.runtime.tick.max(0) as u32;
    predictor.start(start, &motion_of(&server.runtime.pilots[0].mech));
    let mut heard = Heard::default();
    let mut dips = 0;
    let ticks = (seconds + 5) * MISSION_SECOND_TICKS;
    for t in start..start + ticks as u32 {
        let _ = world.step(&mut server, &idle);
        for cue in told::cues_of(&server.runtime, 0, &mut dips) {
            if let Cue::Spoken { head, .. } = cue {
                heard.told.push((head, server.runtime.tick));
            }
        }
        predictor.step(t, &idle[0], &[]);
        let sandbox = &predictor.session().runtime;
        for line in told::own_spoken(sandbox, 0) {
            heard.own.push((line.head, sandbox.tick));
        }
    }
    heard
}

/// **An announcement both make is heard once, the server's**: the player's
/// star timing out ("Mission time exceeded", spoken by the announcer and
/// no computer line of his) is told him by the server, and his prediction,
/// which runs the same clock and the same star and announced it on the
/// same tick (2172, heard twice before `told::own_spoken` kept only its
/// own computer lines' spoken half), keeps none of it.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_star_timing_out_is_announced_once() {
    let (_, bytes) = archive();
    let heard = time_out(&bytes, 12);
    println!(
        "told {:?}; the prediction's own {:?}",
        heard.told, heard.own
    );
    assert!(!heard.told.is_empty(), "the server announced the time-out");
    // The control: his own computer line's spoken half (the start's
    // reactor line) is still his prediction's, at once.
    assert!(!heard.own.is_empty(), "his own lines are kept");
    let twice: Vec<i32> = heard
        .told
        .iter()
        .filter(|(head, _)| heard.own.iter().any(|(h, _)| h == head))
        .map(|(head, _)| *head)
        .collect();
    assert!(twice.is_empty(), "heard twice: {twice:?}");
}
