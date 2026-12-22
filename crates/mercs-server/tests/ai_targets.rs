//! **Whom a scene's AI engages in a net game** (ADR 0120; the owner's
//! "AI players are not aiming at me"): on bet1scn1, a pilot put 150 m from
//! an AI actor that sees him hostile is taken as its target, as the one
//! pilot of a one-pilot match is (the control), and its weapons reach him.
//!
//! Archive-backed (`MERCS_PRJ`), so `#[ignore]`d.

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::ai::ActorAllegiance;
use mercs_sim::movement::Vector3;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// What the AI did about pilot 0 over the run.
#[derive(Debug, Default)]
struct Engaged {
    /// The AI actors that see him hostile, alive at the start.
    hostile: usize,
    /// The ticks on which any of them named him as its working or
    /// persistent target, and the first.
    held_ticks: u32,
    first_held: Option<u32>,
    /// How many of them named him at least once.
    holders: usize,
    /// Their shots that landed: on him, and on anything.
    hits_on_him: u32,
    hits: u32,
    /// His armour and structure lost, in all.
    lost: f32,
}

fn total(session: &Session) -> f32 {
    session.runtime.pilots[0]
        .mech
        .sections
        .iter()
        .map(|s| s.front_armor + s.rear_armor + s.internal)
        .sum()
}

/// A `pilots`-pilot match on bet1scn1, every Mech started up; pilot 0 put
/// 150 m from the nearest AI actor that sees him hostile, facing it, and
/// left standing for 60 s.
fn engaged(bytes: &[u8], pilots: usize) -> Engaged {
    let settings = mercs_server::match_settings(bytes, "bet1scn1", "cat00std", Ruleset::ENHANCED)
        .expect("the configuration");
    let mut session = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
        .expect("the match assembles")
        .session;
    let mut world = WorldView::default();
    let idle = vec![ActionState::default(); pilots];
    let running = mercs_sim::movement::power::RUNNING;
    for _ in 0..2_000 {
        if session
            .runtime
            .pilots
            .iter()
            .all(|p| p.mech.power.state == running)
        {
            break;
        }
        let _ = world.step(&mut session, &idle);
    }
    let runtime = &session.runtime;
    let bots: Vec<usize> = runtime.bots.iter().map(|b| b.ai).collect();
    let handle_of = |slot: usize| {
        runtime
            .actor_handles
            .get(runtime.ai[slot].actor_index)
            .copied()
            .flatten()
    };
    let hostile: Vec<usize> = (0..runtime.ai.len())
        .filter(|&s| !bots.contains(&s) && !runtime.ai[s].mech.destroyed)
        .filter(|&s| {
            handle_of(s).is_some_and(|h| {
                runtime.relation_to(0, h.slot()) == Some(ActorAllegiance::Opposing)
            })
        })
        .collect();
    let me = runtime.pilots[0].mech.position;
    let distance = |s: usize| {
        let at = runtime.ai[s].mech.position;
        (at.x - me.x).hypot(at.z - me.z)
    };
    let nearest = *hostile
        .iter()
        .min_by(|a, b| distance(**a).total_cmp(&distance(**b)))
        .expect("an AI actor that sees him hostile");
    let there = runtime.ai[nearest].mech.position;
    let him = runtime.shot_source(0);
    // 150 m south of it, facing it.
    let (x, z) = (there.x, there.z - 15_000.0);
    let y = runtime.support.height_at(x, z, there.y + 5_000.0);
    let at = Vector3 { x, y, z };
    {
        let m = &mut session.runtime.pilots[0].mech;
        m.position = at;
        m.integrated_position = at;
        m.heading_degrees = 0.0;
    }
    let mut out = Engaged {
        hostile: hostile.len(),
        ..Engaged::default()
    };
    let before = total(&session);
    let mut held_by = vec![false; hostile.len()];
    let sources: Vec<u32> = hostile
        .iter()
        .map(|&s| session.runtime.ai_shot_source(s))
        .collect();
    for t in 0..60 * 181u32 {
        let _ = world.step(&mut session, &idle);
        for impact in &session.runtime.step_impacts {
            if sources.contains(&impact.source) {
                out.hits += 1;
                if impact.target == him {
                    out.hits_on_him += 1;
                }
            }
        }
        let mut any = false;
        for (n, &s) in hostile.iter().enumerate() {
            let targets = session.runtime.ai[s].rules.targets;
            if [targets.working, targets.persistent]
                .into_iter()
                .any(|h| h != 0 && u32::from(h) == him)
            {
                held_by[n] = true;
                any = true;
            }
        }
        if any {
            out.held_ticks += 1;
            out.first_held.get_or_insert(t);
        }
    }
    out.holders = held_by.iter().filter(|h| **h).count();
    out.lost = before - total(&session);
    out
}

#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_scenes_ai_engages_a_net_pilot_as_it_engages_the_one_pilot() {
    let bytes = archive();
    let control = engaged(&bytes, 1);
    let four = engaged(&bytes, 4);
    println!("one pilot (the control): {control:?}");
    println!("four pilots: {four:?}");
    assert!(
        control.hostile > 0 && four.hostile > 0,
        "AI actors that see him hostile"
    );
    assert!(
        control.held_ticks > 0,
        "the control: the AI takes the one pilot as its target"
    );
    // As long, and by as many, as the one pilot of the control.
    assert_eq!(
        (four.held_ticks, four.holders),
        (control.held_ticks, control.holders),
        "the AI takes a net game's pilot 0 as its target as it takes the one pilot"
    );
}
