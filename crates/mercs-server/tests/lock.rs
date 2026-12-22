//! **A missile lock in a net game** (ADR 0114, *As built*, the owner's
//! flight of `4f10b6c6`): the server's simulation earns pilot 0's lock on a
//! target held in his reticle, an AI actor's or another pilot's, under the
//! same rules single player's does; the lock reaches him in his own status;
//! a missile fired while locked steers at the target and strikes it.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test -p mercs-server --test lock -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::Session;
use mercs_session::flight_record::SimInput;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

mod common;
use common::fight_rules_as_measured;

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// The match with `pilots` pilots under `ruleset`, stepped until pilot 0's
/// Mech has started up.
fn started(bytes: &[u8], ruleset: Ruleset, pilots: usize) -> Session {
    let settings =
        mercs_server::match_settings(bytes, SCENE, MECH, ruleset).expect("the configuration");
    let mut session = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
        .expect("the match assembles")
        .session;
    let idle = vec![ActionState::default(); pilots];
    for _ in 0..2_000 {
        if session.runtime.pilots[0].mech.power.state == mercs_sim::movement::power::RUNNING {
            break;
        }
        session.step_pilots(&idle);
    }
    assert_eq!(
        session.runtime.pilots[0].mech.power.state,
        mercs_sim::movement::power::RUNNING,
        "pilot 0 starts up"
    );
    session
}

/// The point `metres` along pilot 0's aim from his Mech, sideways by
/// `aside` metres, on the ground there.
fn ahead(runtime: &MissionRuntime, metres: f32, aside: f32) -> Vector3 {
    let mech = &runtime.pilots[0].mech;
    let aim = mech.aim_direction();
    let flat = (aim.x * aim.x + aim.z * aim.z).sqrt().max(1e-6);
    let (fx, fz) = (aim.x / flat, aim.z / flat);
    let x = mech.position.x + fx * metres * 100.0 - fz * aside * 100.0;
    let z = mech.position.z + fz * metres * 100.0 + fx * aside * 100.0;
    let y = runtime.support.height_at(x, z, mech.position.y + 5_000.0);
    Vector3 { x, y, z }
}

/// Which of the match's actors the lock is held on.
#[derive(Debug, Clone, Copy)]
enum Held {
    /// Another pilot's Mech.
    Pilot(usize),
    /// An AI actor's, by its index in `runtime.ai`.
    Ai(usize),
}

fn handle_of(runtime: &MissionRuntime, held: Held) -> TargetHandle {
    match held {
        Held::Pilot(p) => TargetHandle(u16::try_from(runtime.shot_source(p)).expect("a handle")),
        Held::Ai(i) => runtime.actor_handles[runtime.ai[i].actor_index].expect("a world actor"),
    }
}

fn place(runtime: &mut MissionRuntime, held: Held, at: Vector3) {
    let mech = match held {
        Held::Pilot(p) => &mut runtime.pilots[p].mech,
        Held::Ai(i) => &mut runtime.ai[i].mech,
    };
    mech.position = at;
    mech.integrated_position = at;
}

/// The impact effects of pilot 0's guided weapons and of none of his
/// others.
fn guided_effects(runtime: &MissionRuntime) -> Vec<i32> {
    let weapons = &runtime.pilots[0].mech.spec.weapons;
    let of = |guided: bool| -> Vec<i32> {
        weapons
            .iter()
            .filter(|w| w.class.guided == guided)
            .map(|w| w.class.impact_effect)
            .collect()
    };
    let others = of(false);
    of(true)
        .into_iter()
        .filter(|e| !others.contains(e))
        .collect()
}

/// What holding `held` in pilot 0's reticle did on the server.
#[derive(Debug)]
#[allow(dead_code, reason = "printed with the result")]
struct Holding {
    /// The tick the lock was made, ticks after the hold began.
    locked_after: Option<u32>,
    conditions: mercs_sim::target_lock::LockConditions,
    /// His own status's lock, as the server would send it.
    told: Option<mercs_net::msg::OwnStatus>,
    /// The seeker targets his shots carried after he fired.
    seekers: Vec<Option<u32>>,
    /// The tick (after firing) of the first impact on the target, and how
    /// far it had moved aside meanwhile, metres.
    struck_after: Option<u32>,
    /// His guided weapons' shots that struck the target.
    shots_on_target: usize,
    /// His shots' impacts on anything else, by what they struck.
    struck_elsewhere: std::collections::BTreeMap<u32, usize>,
}

/// Hold `held` `metres` ahead of pilot 0's aim, with his target on it when
/// `targeted` (the control holds none) and his guided weapon selected (the
/// classic rule locks the selected weapon's), until the lock is made (or
/// 3 s); then fire every weapon, move the target `dodge` metres aside, and
/// follow the shots for 4 s.
fn hold(session: &mut Session, held: Held, targeted: bool, metres: f32, dodge: f32) -> Holding {
    let pilots = session.runtime.pilots.len();
    let idle = vec![ActionState::default(); pilots];
    let handle = handle_of(&session.runtime, held);
    let id = u32::from(handle.0);
    let target = targeted.then_some(handle);
    let mut world = mercs_server::world_view::WorldView::default();
    let weapons = &session.runtime.pilots[0].mech.spec.weapons;
    let guided = (0..weapons.len())
        .find(|&s| weapons[s].class.guided)
        .expect("a guided weapon");
    // What his guided weapons' impacts are (their impact effect): what a
    // hit by one of his missiles is told apart by.
    let missiles = guided_effects(&session.runtime);
    world.order(session, 0, SimInput::SelectWeapon(Some(guided)));
    let mut locked_after = None;
    for t in 0..550 {
        let at = ahead(&session.runtime, metres, 0.0);
        place(&mut session.runtime, held, at);
        session.runtime.pilots[0].lock = target;
        world.step(session, &idle);
        if session.runtime.pilots[0].missile_lock.locked {
            locked_after = Some(t);
            break;
        }
    }
    let conditions = session.runtime.pilots[0].missile_lock_conditions;
    let own_id = session.runtime.shot_source(0);
    let told = world
        .picture(session)
        .actors
        .get(&own_id)
        .and_then(|a| a.private.clone());
    // Fire every ready weapon once, then the target steps aside.
    let mut fire = idle.clone();
    fire[0].fire_all = true;
    let at = ahead(&session.runtime, metres, 0.0);
    place(&mut session.runtime, held, at);
    world.step(session, &fire);
    let mut seekers: Vec<Option<u32>> = Vec::new();
    let aside = ahead(&session.runtime, metres, dodge);
    let mut struck_after = None;
    let mut shots_on_target = 0;
    let mut struck_elsewhere = std::collections::BTreeMap::new();
    for t in 0..730 {
        place(&mut session.runtime, held, aside);
        world.step(session, &idle);
        for p in session.runtime.projectiles.iter() {
            if p.source == own_id && !seekers.contains(&p.target) {
                seekers.push(p.target);
            }
        }
        for i in &session.runtime.step_impacts {
            if i.source == own_id && i.target != id {
                *struck_elsewhere.entry(i.target).or_insert(0) += 1;
            }
        }
        let on = session
            .runtime
            .step_impacts
            .iter()
            .filter(|i| i.target == id && i.source == own_id && missiles.contains(&i.impact_effect))
            .count();
        if on > 0 && struck_after.is_none() {
            struck_after = Some(t);
        }
        shots_on_target += on;
    }
    Holding {
        locked_after,
        conditions,
        told,
        seekers,
        struck_after,
        shots_on_target,
        struck_elsewhere,
    }
}

/// The first AI actor with a world handle that stands on the ground: its
/// body origin within 20 m of its frame (a helicopter's is 100 m up).
fn an_ai_mech(runtime: &MissionRuntime) -> usize {
    (0..runtime.ai.len())
        .find(|&i| {
            let mech = &runtime.ai[i].mech;
            runtime.actor_handles[runtime.ai[i].actor_index].is_some()
                && !mech.destroyed
                && mech.classic_origin().y - mech.position.y < 2_000.0
        })
        .expect("an AI actor on the ground")
}

/// How far ahead the target is held, and how far aside it steps after he
/// fires, metres: inside the rise in the ground 55 m out along pilot 0's
/// first aim on bet1scn1, which a missile flying low at a Mech beyond
/// strikes.
const HELD_AT: f32 = 45.0;
const DODGE: f32 = 8.0;

/// Enhanced with the recovered seeker (`MissileAgility::Recovered`, the rule
/// before `RULE` 111). These tests check a net game's lock: made by the
/// server, told to the pilot, carried by his guided shots, which follow the
/// target [`DODGE`] aside and strike it. `RULE` 111 (ADR 0226, the owner's
/// ask) makes guided missiles turn less sharply exactly so that a step aside
/// beats them, so under it the step these tests take is a successful dodge;
/// that rule's own evidence is `mercs-session`'s `missile_juke` test. Pinned
/// here so the lock is still shown homing (2026-12-05, the round's archive run).
fn enhanced_recovered_seeker() -> Ruleset {
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.missile_agility = mercs_campaign::ruleset::MissileAgility::Recovered;
    ruleset
}

/// The lock on `held` in both rule sets: made, told in his status, latched
/// onto his guided shots, which follow the target aside and strike it;
/// the control (no target held) fires the same and strikes nothing there.
/// These tests count a net game's lock on a target held in pilot 0's
/// reticle by his guided shots that strike it in ten seconds, so the fight
/// is held as when this was measured (`common::fight_rules_as_measured`, the
/// AI's trigger at the cursor) and Enhanced's seeker as
/// [`enhanced_recovered_seeker`] pins it.
fn locks_and_homes(name: &str, dodge: f32, held: impl Fn(&MissionRuntime) -> Held) {
    let bytes = archive();
    for (rules, ruleset) in [
        (
            "enhanced",
            fight_rules_as_measured(enhanced_recovered_seeker()),
        ),
        ("classic", fight_rules_as_measured(Ruleset::CLASSIC)),
    ] {
        let mut session = started(&bytes, ruleset, 2);
        let on = held(&session.runtime);
        let id = u32::from(handle_of(&session.runtime, on).0);
        let h = hold(&mut session, on, true, HELD_AT, dodge);
        println!("{rules} {name}: {h:#?}");
        let mut session = started(&bytes, ruleset, 2);
        let off = held(&session.runtime);
        let control = hold(&mut session, off, false, HELD_AT, dodge);
        println!("{rules} {name}, no target held (the control): {control:#?}");
        assert!(
            h.locked_after.is_some(),
            "{rules}: the lock on {name} is made"
        );
        let told = h.told.as_ref().expect("his own status");
        assert!(told.lock.locked, "{rules}: his status tells the lock");
        assert!(
            h.seekers.contains(&Some(id)),
            "{rules}: a guided shot carries the target"
        );
        assert!(
            h.shots_on_target > 0,
            "{rules}: guided shots follow {name} aside and strike it"
        );
        assert!(control.locked_after.is_none() && !control.told.expect("status").lock.locked);
        assert!(control.seekers.iter().all(Option::is_none));
        assert_eq!(
            control.shots_on_target, 0,
            "{rules}: unguided, the same shots miss {name} aside"
        );
    }
}

/// What is held in pilot 0's reticle, each in both rule sets: another pilot
/// (the rows were `the_server_locks_another_pilot_held_in_the_reticle_and_its_missiles_home`)
/// and an AI actor (`the_server_locks_an_ai_actor_held_in_the_reticle_and_its_missiles_home`).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_server_locks_what_is_held_in_the_reticle_and_its_missiles_home() {
    locks_and_homes("pilot 1", DODGE, |_| Held::Pilot(1));
    // A wider step aside: the scene's first AI actor on the ground is
    // wider than a Mech, and unguided missiles still strike it 8 m aside.
    locks_and_homes("an AI actor", 20.0, |runtime| Held::Ai(an_ai_mech(runtime)));
}

/// What the prediction did with pilot 0's lock as told (or, the control,
/// not told).
#[derive(Debug)]
struct Predicted {
    /// The lock tone among its sounds for him on the step after the telling.
    tone: bool,
    /// The seeker targets of his shots in flight after he fired.
    seekers: Vec<Option<u32>>,
    /// Its shots that struck the target where it was told it stands.
    struck: usize,
}

/// **The client's side**: a prediction of pilot 0 (the match as a client
/// assembles it, his Mech alone), started from the server's state after
/// start-up, told (when `told`) his lock made on pilot 1's Mech and where
/// that Mech is drawn, [`HELD_AT`] ahead and then [`DODGE`] aside after he
/// fires.
fn predict_told(bytes: &[u8], told: bool) -> Predicted {
    use mercs_netclient::predict::{Predictor, Smoothing, motion_of};
    let server = started(bytes, enhanced_recovered_seeker(), 2);
    let settings = mercs_server::match_settings(bytes, SCENE, MECH, enhanced_recovered_seeker())
        .expect("the configuration");
    let client = mercs_session::net_game::assemble_pilots(bytes, &settings, 2)
        .expect("the match assembles")
        .session;
    let mut predictor = Predictor::new(client, 0, Smoothing::default());
    let tick = server.runtime.tick.max(0) as u32;
    predictor.start(tick, &motion_of(&server.runtime.pilots[0].mech));
    let handle = handle_of(&server.runtime, Held::Pilot(1));
    let id = u32::from(handle.0);
    let missiles = guided_effects(&server.runtime);
    assert!(!missiles.is_empty(), "his missiles are told apart");
    // Pilot 1's Mech where the client draws it, and its body origin.
    let mut drawn = server.runtime.pilots[1].mech.clone();
    let mut tell = |predictor: &mut Predictor, aside: f32| {
        drawn.position = ahead(&predictor.session().runtime, HELD_AT, aside);
        if told {
            let lock = mercs_sim::target_lock::TargetLock {
                dwell_ticks: 0,
                acquiring: true,
                locked: true,
                in_cone: true,
            };
            predictor.tell_lock(lock, Some(handle), true);
            predictor.tell_target_at(
                handle,
                drawn.position,
                drawn.heading_degrees,
                drawn.classic_origin(),
            );
        }
    };
    let idle = ActionState::default();
    let mut next = tick;
    tell(&mut predictor, 0.0);
    predictor.step(next, &idle, &[]);
    next += 1;
    let tone = predictor
        .session()
        .runtime
        .sounds_of(0)
        .iter()
        .any(|r| r.resource == mercs_sim::audio::LOCK_MADE_SOUND);
    tell(&mut predictor, 0.0);
    let fire = ActionState {
        fire_all: true,
        ..ActionState::default()
    };
    predictor.step(next, &fire, &[]);
    next += 1;
    let mut seekers = Vec::new();
    let mut struck = 0;
    for _ in 0..730 {
        tell(&mut predictor, DODGE);
        predictor.step(next, &idle, &[]);
        next += 1;
        for p in predictor.session().runtime.projectiles.iter() {
            if !seekers.contains(&p.target) {
                seekers.push(p.target);
            }
        }
        struck += predictor
            .session()
            .runtime
            .step_impacts
            .iter()
            .filter(|i| i.target == id && missiles.contains(&i.impact_effect))
            .count();
    }
    Predicted {
        tone,
        seekers,
        struck,
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_prediction_told_the_lock_sounds_its_tone_and_its_missiles_steer_at_the_target() {
    let bytes = archive();
    let told = predict_told(&bytes, true);
    let control = predict_told(&bytes, false);
    println!("told: {told:#?}\nnot told (the control): {control:#?}");
    let id = Some(u32::from(
        handle_of(
            &started(&bytes, Ruleset::ENHANCED, 2).runtime,
            Held::Pilot(1),
        )
        .0,
    ));
    assert!(told.tone, "the lock tone sounds for him");
    assert!(
        told.seekers.contains(&id),
        "his guided shots carry the target"
    );
    assert!(
        told.struck > 0,
        "they follow it aside and strike it as drawn"
    );
    assert!(!control.tone && control.seekers.iter().all(Option::is_none));
    assert_eq!(control.struck, 0, "untold, his shots never reach it there");
}
