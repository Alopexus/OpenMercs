//! **Who won** (the multiplayer gaps' group 1; ADR 0116): a pilot's kill of
//! another pilot in a net game, as the server's tally reads it from the
//! simulation, says it on the console and puts it on the board it sends.
//!
//! Pilot 1, put on ground level with pilot 0 40-150 m off and turned to
//! face him (his weapons fire level, so from a rise they pass over him),
//! fires all he has at pilot 0, whom `WorldView::weaken` (the self-test's
//! `--weaken`) left with no armour and a sliver of structure, so the first
//! shots kill him and the death is pilot 1's (a `--kill` death has no
//! attacker and scores nothing; the control below).
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test scores -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::ScoreLeader;
use mercs_server::score::Scorer;
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::movement::Vector3;

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// The match with two pilots, both started up, pilot 1 put level with
/// pilot 0 and facing him.
fn facing(bytes: &[u8]) -> (Session, WorldView) {
    let settings = mercs_server::match_settings(bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration");
    let mut session = mercs_session::net_game::assemble_pilots(bytes, &settings, 2)
        .expect("the match assembles")
        .session;
    let mut world = WorldView::new();
    let idle = vec![ActionState::default(); 2];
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
    // Both on the ground as the relief has it (the support's query does
    // not read the relief), pilot 1 where it stands nearest pilot 0's own
    // height: his weapons fire level from the cockpit, so from a rise every
    // shot passes over pilot 0's head (120 m east the ground stands 9 m
    // higher, and no shot struck him in 3000 ticks).
    let ground = |session: &Session, x: f32, z: f32, above: f32| {
        let support = &session.runtime.support;
        let floor = support.height_at(x, z, above + 5_000.0);
        let relief = support.relief().and_then(|r| r.height_at(x, z));
        relief.map_or(floor, |r| r.max(floor))
    };
    let start = session.runtime.pilots[0].mech.position;
    let centre = Vector3 {
        y: ground(&session, start.x, start.z, start.y),
        ..start
    };
    // Round pilot 0 every 30 degrees, 40 to 150 m out; facing him (a
    // heading's forward is (sin, cos) in x and z).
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
    println!(
        "pilot 0 raised {:.1} m to the ground; pilot 1 {:.0} m off on a bearing of {:.0}, {:.1} m above him",
        (centre.y - start.y) / 100.0,
        ((at.x - centre.x).powi(2) + (at.z - centre.z).powi(2)).sqrt() / 100.0,
        heading - 180.0,
        (at.y - centre.y) / 100.0
    );
    for (pilot, at, facing) in [(0, centre, None), (1, at, Some(heading))] {
        let m = &mut session.runtime.pilots[pilot].mech;
        m.position = at;
        m.integrated_position = at;
        if let Some(facing) = facing {
            m.heading_degrees = facing;
        }
    }
    (session, world)
}

/// Steps with pilot 1 firing until pilot 0's Mech is down or `ticks`
/// pass, the tally looked at after each step as the host does; the
/// console's lines.
fn fight(
    session: &mut Session,
    world: &mut WorldView,
    scorer: &mut Scorer,
    ticks: u32,
) -> Vec<String> {
    let mut lines = Vec::new();
    for t in 0..ticks {
        let mut inputs = vec![ActionState::default(); 2];
        inputs[1].fire_all = t % 2 == 0;
        // The shooter kept whole.
        let shooter = &mut session.runtime.pilots[1].mech;
        shooter.sections = shooter.undamaged;
        let _ = world.step(session, &inputs);
        let update = scorer.update(&world.tally(session), world.tick(session));
        lines.extend(update.lines);
        if session.runtime.pilots[0].mech.destroyed {
            break;
        }
    }
    lines
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_pilots_kill_is_scored_named_and_sent() {
    let bytes = archive();
    let (mut session, mut world) = facing(&bytes);
    let mut scorer = Scorer::new(world.pilot_slots(&session));
    scorer.joined(0, "Ann");
    scorer.joined(1, "Bob");
    let victim = session.runtime.shot_source(0);
    assert!(world.weaken(&mut session, victim), "pilot 0 weakened");
    let lines = fight(&mut session, &mut world, &mut scorer, 3_000);
    for line in &lines {
        println!("{line}");
    }
    assert!(session.runtime.pilots[0].mech.destroyed, "pilot 0 died");
    let groups = session.runtime.player_groups();
    println!(
        "groups {groups:?}, killed_by {:?}",
        session.runtime.killed_by
    );
    assert_eq!(
        session
            .runtime
            .killed_by
            .get(&(victim as u16))
            .copied()
            .flatten(),
        Some(session.runtime.shot_source(1)),
        "the death is pilot 1's"
    );
    let apart = groups[0] != groups[1];
    let kill = lines
        .iter()
        .find(|l| l.starts_with("server: kill: Bob (slot 1)"))
        .expect("a kill line");
    assert!(kill.contains("Ann (slot 0)"), "{kill}");
    assert_eq!(kill.contains("teammate"), !apart, "{kill}");
    let bob = scorer.board().line(1).expect("Bob's line").clone();
    let ann = scorer.board().line(0).expect("Ann's line").clone();
    let point = if apart { 1 } else { -1 };
    assert_eq!((bob.score, bob.kills), (point, point), "Bob's line");
    assert_eq!((ann.score, ann.kills), (0, 0), "Ann's line");
    if apart {
        assert_eq!(scorer.board().leader, Some(ScoreLeader::Player(1)));
        assert!(
            lines
                .iter()
                .any(|l| l == "server: scores: Bob 1, Ann 0; leader Bob"
                    || l == "server: scores: Ann 0, Bob 1; leader Bob"),
            "the scores line"
        );
        assert_eq!(
            scorer.final_line(),
            "server: final scores: Ann 0, Bob 1; winner Bob (1)"
        );
    }

    // **The control** (was `a_death_with_no_attacker_scores_nothing`): a
    // `--kill` death (no attacker) scores nothing and the console names no
    // kill.
    let (mut session, mut world) = facing(&bytes);
    let mut scorer = Scorer::new(world.pilot_slots(&session));
    scorer.joined(0, "Ann");
    scorer.joined(1, "Bob");
    let victim = session.runtime.shot_source(0);
    let idle = vec![ActionState::default(); 2];
    let mut lines = Vec::new();
    for _ in 0..600 {
        let _ = world.kill(&mut session, victim, false);
        let _ = world.step(&mut session, &idle);
        lines.extend(
            scorer
                .update(&world.tally(&session), world.tick(&session))
                .lines,
        );
    }
    assert!(
        session.runtime.pilots[0].mech.destroyed,
        "the control: pilot 0 died"
    );
    assert!(lines.is_empty(), "the control: {lines:?}");
    assert!(
        scorer
            .board()
            .players
            .iter()
            .all(|l| l.score == 0 && l.kills == 0),
        "the control: a death with no attacker scores nothing"
    );
}
