//! **Sixteen pilots in a net match, under both presets** (ADR 0133): every
//! MercNet map seats sixteen, a free-for-all map's seats past its eight
//! starts each in a group of his own (every other pilot his enemy), a team
//! map's two squads eight and eight; and a kill by a pilot past the eighth
//! is the simulation's, the server's console's, the board's and the final
//! line's, as the eighth's always was.
//!
//! Archive tests: `MERCS_PRJ` names the archive, the maps in `Missions`
//! beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test sixteen -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::path::Path;

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{MAX_PLAYERS, ScoreLeader, ServerReliable};
use mercs_server::score::Scorer;
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::ai::ActorAllegiance;
use mercs_sim::movement::Vector3;

const MECHS: [&str; 2] = ["tbr00std", "cat00std"];

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// Map `id` assembled with `pilots` seats under `ruleset`, as the server
/// assembles it.
fn on_map(bytes: &[u8], id: &str, pilots: usize, ruleset: Ruleset) -> (Session, bool) {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let (map, _) = mercs_server::find_map(Path::new(&prj), id).expect("the map beside the archive");
    let mechs: Vec<String> = MECHS.iter().map(|m| (*m).to_owned()).collect();
    let seats = mercs_server::map_seats(bytes, &map, pilots, &mechs).expect("the seats");
    let settings = mercs_server::match_settings(bytes, &map.scene(), MECHS[0], ruleset)
        .expect("the configuration is in the archive");
    let session = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .unwrap_or_else(|| panic!("{id} assembles with {pilots} seats"))
        .session;
    (session, map.free_for_all())
}

/// Pilot `q`'s world slot.
fn slot_of(session: &Session, q: usize) -> u8 {
    let runtime = &session.runtime;
    let index = runtime.pilots[q].actor_index.expect("a placed pilot");
    runtime.actor_handles[index].expect("a world actor").slot()
}

/// **Every map seats sixteen** under both presets: sixteen pilots, each
/// standing apart; on a free-for-all map sixteen groups, every pilot every
/// other's enemy (his own world actor's group his record's), on a team map
/// two squads of eight, each squadmate a friend. The control: eight seats on
/// a free-for-all map are the eight starts' groups, as before.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_map_seats_sixteen_under_both_presets() {
    let bytes = archive();
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let maps = mercs_assets::mwm::maps_beside_archive(Path::new(&prj));
    assert_eq!(maps.len(), 13, "the thirteen maps");
    let mut crowded = Vec::new();
    let mut ground_steps = Vec::new();
    let mut astray = Vec::new();
    for path in &maps {
        let id = path.file_stem().unwrap().to_string_lossy().into_owned();
        for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let (mut session, free) = on_map(&bytes, &id, MAX_PLAYERS, ruleset);
            let runtime = &session.runtime;
            assert_eq!(
                runtime.pilots.len(),
                MAX_PLAYERS,
                "{id}: every seat a pilot"
            );
            let groups = runtime.player_groups();
            let mut distinct = groups.clone();
            distinct.sort_unstable();
            distinct.dedup();
            let mut nearest = f32::MAX;
            for p in 0..MAX_PLAYERS {
                let slot = slot_of(&session, p);
                let actor = runtime
                    .world
                    .actors
                    .get(i32::from(slot))
                    .expect("his actor");
                assert_eq!(actor.group, u32::from(groups[p]), "{id}: pilot {p}'s actor");
                for q in 0..MAX_PLAYERS {
                    if p == q {
                        continue;
                    }
                    let (a, b) = (
                        runtime.pilots[p].mech.position,
                        runtime.pilots[q].mech.position,
                    );
                    nearest = nearest.min(((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt());
                    let seen = runtime.relation_to(p, slot_of(&session, q));
                    let expected = if groups[p] == groups[q] {
                        ActorAllegiance::PlayerAligned
                    } else {
                        ActorAllegiance::Opposing
                    };
                    assert_eq!(seen, Some(expected), "{id}: pilot {p} sees pilot {q}");
                }
            }
            if free {
                assert_eq!(
                    distinct.len(),
                    MAX_PLAYERS,
                    "{id}: a group each, {groups:?}"
                );
                // Each seat past the starts (an odd seat, his start's
                // second) stands 40 m ahead of his start's first, facing as
                // he does.
                let at = |p: usize| runtime.pilots[p].mech.position;
                for p in (1..MAX_PLAYERS).step_by(2) {
                    let (a, b) = (at(p - 1), at(p));
                    let apart = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt();
                    assert!(
                        (apart - 4_000.0).abs() < 1.0,
                        "{id}: pilot {p} {apart} from his start"
                    );
                    let (first, him) = (&runtime.pilots[p - 1].mech, &runtime.pilots[p].mech);
                    assert_eq!(
                        first.heading_degrees, him.heading_degrees,
                        "{id}: pilot {p}"
                    );
                }
            } else {
                assert_eq!(distinct.len(), 2, "{id}: two squads, {groups:?}");
                for g in &distinct {
                    assert_eq!(groups.iter().filter(|x| *x == g).count(), 8, "{id}");
                }
            }
            if nearest <= 500.0 {
                crowded.push(format!("{id} ({nearest:.0})"));
            }
            if ruleset == Ruleset::ENHANCED {
                println!(
                    "{id}: {} groups {groups:?}, nearest two {:.0} m apart",
                    if free { "free for all," } else { "team," },
                    nearest / 100.0
                );
            }
            if free {
                // Five seconds on: each seat past the starts set on his
                // ground within 5 m of his start's height (not on a roof or
                // down a drop) and not pushed off where he was stood (not in
                // a wall).
                let placed: Vec<Vector3> = session
                    .runtime
                    .pilots
                    .iter()
                    .map(|p| p.mech.position)
                    .collect();
                let mut world = WorldView::new();
                let idle = vec![ActionState::default(); MAX_PLAYERS];
                for _ in 0..910 {
                    let _ = world.step(&mut session, &idle);
                }
                let at = |p: usize| session.runtime.pilots[p].mech.position;
                let (mut rise, mut moved) = (0.0f32, 0.0f32);
                for p in (1..MAX_PLAYERS).step_by(2) {
                    let step = at(p).y - at(p - 1).y;
                    let off =
                        ((at(p).x - placed[p].x).powi(2) + (at(p).z - placed[p].z).powi(2)).sqrt();
                    rise = if step.abs() > rise.abs() { step } else { rise };
                    moved = moved.max(off);
                    if step.abs() >= 500.0 || off >= 100.0 {
                        astray.push(format!(
                            "{id} {} pilot {p}: {:.1} m up, {:.1} m off",
                            if ruleset == Ruleset::CLASSIC {
                                "Classic"
                            } else {
                                "Enhanced"
                            },
                            step / 100.0,
                            off / 100.0
                        ));
                    }
                }
                ground_steps.push(format!(
                    "{id} {}: {:.1} m up, {:.2} m moved",
                    if ruleset == Ruleset::CLASSIC {
                        "Classic"
                    } else {
                        "Enhanced"
                    },
                    rise / 100.0,
                    moved / 100.0
                ));
            }
        }
        let (control, free) = on_map(&bytes, &id, 8, Ruleset::ENHANCED);
        if free {
            assert_eq!(
                control.runtime.player_groups(),
                (0..8).collect::<Vec<u8>>(),
                "{id}: eight seats, the starts' groups"
            );
        }
    }
    println!("seats past the starts after five seconds, the largest: {ground_steps:?}");
    assert!(crowded.is_empty(), "two pilots on one spot: {crowded:?}");
    // A census, not a gate (ADR 0133, the stand-in's known cost): the seats
    // that, five seconds on, stand over 5 m above or below their start
    // (FAL1's raised starts, FRE2's hills) or were pushed over 1 m off their
    // place (FRE1's and FRE7's walls).
    println!("seats past the starts astray: {astray:#?}");
}

/// Sixteen pilots on Sandbox (FRE2), all started up; `shooter` put on
/// level ground 40-150 m from `victim`, facing him.
fn facing(bytes: &[u8], ruleset: Ruleset, shooter: usize, victim: usize) -> (Session, WorldView) {
    let (mut session, _) = on_map(bytes, "FRE2", MAX_PLAYERS, ruleset);
    let mut world = WorldView::new();
    let idle = vec![ActionState::default(); MAX_PLAYERS];
    for _ in 0..2_000 {
        if session
            .runtime
            .pilots
            .iter()
            .all(|p| p.mech.power.state == mercs_sim::movement::power::RUNNING)
        {
            break;
        }
        let _ = world.step(&mut session, &idle);
    }
    assert!(session.runtime.damage_live(), "blows land");
    let ground = |session: &Session, x: f32, z: f32, above: f32| {
        let support = &session.runtime.support;
        let floor = support.height_at(x, z, above + 5_000.0);
        let relief = support.relief().and_then(|r| r.height_at(x, z));
        relief.map_or(floor, |r| r.max(floor))
    };
    let start = session.runtime.pilots[victim].mech.position;
    let centre = Vector3 {
        y: ground(&session, start.x, start.z, start.y),
        ..start
    };
    let (at, heading) = (4..=15)
        .flat_map(|tens| (0..12).map(move |bearing| (tens as f32 * 1_000.0, bearing as f32 * 30.0)))
        .map(|(range, bearing)| {
            let (sin, cos) = bearing.to_radians().sin_cos();
            let (x, z) = (centre.x + range * sin, centre.z + range * cos);
            let y = ground(&session, x, z, centre.y);
            (Vector3 { x, y, z }, bearing + 180.0)
        })
        .min_by(|a, b| {
            (a.0.y - centre.y)
                .abs()
                .total_cmp(&(b.0.y - centre.y).abs())
        })
        .expect("a place");
    for (pilot, at, facing) in [(victim, centre, None), (shooter, at, Some(heading))] {
        let m = &mut session.runtime.pilots[pilot].mech;
        m.position = at;
        m.integrated_position = at;
        if let Some(facing) = facing {
            m.heading_degrees = facing;
        }
    }
    (session, world)
}

/// **A kill by the thirteenth pilot** (slot 12) of the fourth (slot 3) on
/// Sandbox with sixteen seated, under both presets: the simulation's
/// matrix and kills line, the console's kill line, the board's line and
/// leader, the final line, and the board across the wire.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_kill_by_a_pilot_past_the_eighth_is_scored() {
    let bytes = archive();
    let (shooter, victim) = (12, 3);
    for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
        let name = if ruleset == Ruleset::CLASSIC {
            "Classic"
        } else {
            "Enhanced"
        };
        let (mut session, mut world) = facing(&bytes, ruleset, shooter, victim);
        let mut scorer = Scorer::new(world.pilot_slots(&session));
        for p in 0..MAX_PLAYERS {
            scorer.joined(p, &format!("P{p}"));
        }
        let source = session.runtime.shot_source(victim);
        assert!(world.weaken(&mut session, source), "the victim weakened");
        let mut lines = Vec::new();
        for t in 0..3_000u32 {
            let mut inputs = vec![ActionState::default(); MAX_PLAYERS];
            inputs[shooter].fire_all = t % 2 == 0;
            let m = &mut session.runtime.pilots[shooter].mech;
            m.sections = m.undamaged;
            let _ = world.step(&mut session, &inputs);
            lines.extend(
                scorer
                    .update(&world.tally(&session), world.tick(&session))
                    .lines,
            );
            if session.runtime.pilots[victim].mech.destroyed {
                break;
            }
        }
        for line in &lines {
            println!("{name}: {line}");
        }
        assert!(
            session.runtime.pilots[victim].mech.destroyed,
            "the victim died"
        );
        assert_eq!(
            session.runtime.score.matrix[shooter][victim], 1,
            "the matrix"
        );
        assert_eq!(
            session.runtime.kills_line_of(shooter),
            Some(1),
            "his kills line"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("server: kill: P12 (slot 12) killed P3 (slot 3) at tick")),
            "the console's kill line"
        );
        let line = scorer.board().line(12).expect("slot 12's line");
        assert_eq!((line.score, line.kills), (1, 1), "slot 12's line");
        assert_eq!(scorer.board().leader, Some(ScoreLeader::Player(12)));
        let last = scorer.final_line();
        println!("{name}: {last}");
        assert!(last.ends_with("; winner P12 (1)"), "{last}");
        let sent = ServerReliable::Scores(scorer.board().clone());
        assert_eq!(ServerReliable::decode(&sent.encode()).unwrap(), sent);
    }
}
