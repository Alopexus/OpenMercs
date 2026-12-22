//! **His own damage, told to his prediction** (ADR 0117), measured in one
//! process with no network, as `predict.rs`'s first test measures the
//! movement: the match as the server steps it and a [`Predictor`] over the
//! match as a client assembles it, its own Mech alone, stepped a lead ahead
//! with the same input and reconciled every snapshot's worth of ticks.
//!
//! Pilot 0 flies the standard run and fires every ready weapon every two
//! seconds; eight seconds in, a blow empties the arm that carries the most
//! of his weapons (`MissionRuntime::strike_player`, through the damage
//! dispatcher as a shot's goes). Twice: **untold** (the control: the
//! prediction reconciled with the movement state alone, as before ADR
//! 0117) and **told** (with the server's damage, as the snapshot carries
//! it). Counted: the prediction's shots from the weapons the server lost
//! after it could have known, its damage against the server's at the end,
//! and the corrections.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test damage -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::time::Instant;

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_netclient::predict::{Predictor, Reconciled, Smoothing, damage_of, motion_of};
use mercs_session::flight_record::{Flight, SimInput};
use mercs_sim::damage::BodyLocation;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn flight_named(name: &str) -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    Flight::load(&path).expect("the standard run's flight")
}

/// The actions in force at flight tick `t`, every ready weapon fired every
/// two seconds.
fn actions_at(flight: &Flight, t: i32) -> ActionState {
    let mut a = match flight.actions.partition_point(|(at, _)| *at <= t) {
        0 => ActionState::default(),
        n => flight.actions[n - 1].1.into(),
    };
    a.fire_all = t % 364 == 0;
    a
}

fn orders_at(flight: &Flight, t: i32) -> Vec<SimInput> {
    flight
        .inputs
        .iter()
        .filter(|r| r.tick == t && r.pilot == 0 && !matches!(r.input, SimInput::Viewer(_)))
        .map(|r| r.input)
        .collect()
}

/// What one run found.
#[derive(Debug)]
struct Run {
    /// The arm struck and the weapons it carried.
    arm: usize,
    lost: Vec<usize>,
    /// The prediction's shots from those weapons once the server's
    /// snapshot after the blow could have told it, and the server's.
    phantom: u32,
    served: u32,
    /// Shots in all, the prediction's and the server's.
    predicted_all: u32,
    served_all: u32,
    compared: u64,
    agreed: u64,
    corrections: usize,
    damage_corrections: u64,
    /// The prediction's damage the server's at the last reconcile, its
    /// bins' rounds aside (a lead ahead, its own shots draw on them first).
    damage_agrees: bool,
}

const LEAD: u32 = 30;
const EVERY: u32 = 6;
/// The blow, flight ticks in: eight seconds, the start-up long done.
const BLOW: u32 = 1_456;
const TICKS: u32 = 4_000;

fn fly(bytes: &[u8], told: bool) -> Run {
    let settings = mercs_server::match_settings(bytes, "bet1scn1", "cat00std", Ruleset::ENHANCED)
        .expect("the configuration");
    let mut server = mercs_session::net_game::assemble(bytes, &settings)
        .expect("the match assembles")
        .session;
    let client = mercs_session::net_game::assemble(bytes, &settings)
        .expect("the match assembles")
        .session;
    let flight = flight_named("bet1scn1-enhanced");
    let mut predictor = Predictor::new(client, 0, Smoothing::default());
    let start = server.runtime.tick.max(0) as u32;
    predictor.start(start, &motion_of(&server.runtime.pilots[0].mech));
    // The arm carrying the most of his weapons.
    let mech = &server.runtime.pilots[0].mech;
    let carried = |arm: u8| -> Vec<usize> {
        (0..mech.slots.len())
            .filter(|&w| mech.slots[w].mount.location == Some(arm))
            .collect()
    };
    let (arm, lost) = [4u8, 5]
        .into_iter()
        .map(|a| (usize::from(a), carried(a)))
        .max_by_key(|(_, w)| w.len())
        .expect("two arms");
    let mut run = Run {
        arm,
        lost: lost.clone(),
        phantom: 0,
        served: 0,
        predicted_all: 0,
        served_all: 0,
        compared: 0,
        agreed: 0,
        corrections: 0,
        damage_corrections: 0,
        damage_agrees: false,
    };
    // The first prediction tick the snapshot after the blow could reach.
    let knowable = start + BLOW + EVERY + LEAD + 1;
    for t in start..start + TICKS {
        while predictor.next_tick().expect("started") <= t + LEAD {
            let p = predictor.next_tick().expect("started");
            let ft = (p - start) as i32;
            predictor.step(p, &actions_at(&flight, ft), &orders_at(&flight, ft));
            for shot in &predictor.mech().last_shots {
                run.predicted_all += 1;
                if p >= knowable && lost.contains(&shot.slot) {
                    run.phantom += 1;
                }
            }
        }
        let ft = (t - start) as i32;
        if t - start == BLOW {
            let location = if arm == 4 {
                BodyLocation::LeftArm
            } else {
                BodyLocation::RightArm
            };
            let s = server.runtime.pilots[0].mech.sections[arm];
            let landed =
                server
                    .runtime
                    .strike_player(0, location, s.front_armor + s.internal + 1.0);
            assert!(landed, "the blow lands");
            println!(
                "  the blow at tick {t}: {}",
                mercs_netclient::predict::losses(&server.runtime.pilots[0].mech)
            );
        }
        for order in orders_at(&flight, ft) {
            server.apply_input_for(0, order);
        }
        server.step(&actions_at(&flight, ft));
        for shot in &server.runtime.pilots[0].mech.last_shots {
            run.served_all += 1;
            if t > start + BLOW && lost.contains(&shot.slot) {
                run.served += 1;
            }
        }
        let now_tick = t + 1;
        if (now_tick - start) % EVERY == 0 {
            let m = &server.runtime.pilots[0].mech;
            let motion = motion_of(m);
            let damage = damage_of(m);
            let told_damage = told.then_some(&damage);
            if let Reconciled::Corrected(c) =
                predictor.reconcile(now_tick, &motion, told_damage, Instant::now())
            {
                println!(
                    "  correction at {}: {:.2} cm {:.3} deg, {} replayed, fields {:?}",
                    c.tick, c.at_tick_cm, c.at_tick_deg, c.replayed, c.fields
                );
            }
            // The prediction's, a lead ahead: nothing in its own steps
            // changes its damage here but its shots' rounds, which it
            // fires a lead before the server does; the rest is the
            // server's or it is not.
            let predicted = mercs_net::damage::OwnDamage {
                rounds: damage.rounds.clone(),
                ..damage_of(predictor.mech())
            };
            run.damage_agrees = predicted == damage;
        }
    }
    let stats = predictor.stats();
    run.compared = stats.compared;
    run.agreed = stats.agreed;
    run.corrections = stats.corrections.len();
    run.damage_corrections = stats.damage_corrections;
    run
}

#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn his_damage_told_to_his_prediction_holds_it_as_the_server_does() {
    let bytes = archive();
    let untold = fly(&bytes, false);
    println!("untold (before ADR 0117): {untold:?}");
    let told = fly(&bytes, true);
    println!("told: {told:?}");
    assert!(
        !untold.lost.is_empty(),
        "the arm struck ({}) carried weapons",
        untold.arm
    );
    // The control reports the lack: the prediction fired what the server
    // had lost, and its damage stayed whole.
    assert_eq!(untold.served, 0, "the server fired nothing of the lost arm");
    assert!(
        untold.phantom > 0,
        "the untold prediction fired the lost arm's weapons"
    );
    assert!(!untold.damage_agrees);
    // Told: nothing of the lost arm fired, the damage the server's, one
    // correction for it, and the prediction agrees again.
    assert_eq!(told.served, 0);
    assert_eq!(told.phantom, 0, "the told prediction fired no lost weapon");
    assert!(
        told.damage_agrees,
        "the prediction's damage is the server's"
    );
    assert!(told.damage_corrections >= 1);
    assert!(
        told.corrections <= untold.corrections + 1,
        "about as many corrections as untold: {} against {}",
        told.corrections,
        untold.corrections
    );
}

/// What the told cues carried of the server's blows, jolts and dips.
#[derive(Debug, Default)]
struct ToldRun {
    /// The server's: his blows (and of them heat alone), projectile jolts,
    /// palette dips.
    blows: u64,
    heat_only: u64,
    jolts: u64,
    dips: u32,
    /// The told cues: blows, jolts, dips, and the most blows in one step.
    hit_cues: u64,
    jolt_cues: u64,
    dip_cues: u64,
    most_a_step: usize,
    /// Cues told to pilot 1, who was struck by nobody here.
    to_the_shooter: u64,
    /// The steps whose presented blows weigh (as the displays' shake and
    /// a PPC's static sum them) other than the server's.
    weighed_otherwise: u64,
    /// The steps whose presented jolts are not the server's projectile
    /// jolts.
    jolted_otherwise: u64,
    /// The copy's palette dips at the end.
    dips_presented: u32,
}

/// The weight the displays' shake reads (`hit_strength`'s sum) and the
/// damage a PPC's static reads (`ppc_loss`'s).
fn weigh(hits: &[mercs_sim::mission_runtime::PlayerHit]) -> (f32, f32) {
    let shake = hits
        .iter()
        .map(|h| h.damage * if h.charged() { 2.0 } else { 1.0 })
        .sum();
    let charged = hits.iter().filter(|h| h.charged()).map(|h| h.damage).sum();
    (shake, charged)
}

/// **His blows, jolts and dips, told** (ADR 0117): a match of two pilots on
/// `lut4scn1`, pilot 1 120 m off facing pilot 0 and firing all he has, every
/// AI actor put 250 m round pilot 0, his centre torso's armour struck off
/// (so a blow there dips the palette), stepped by the server's own
/// [`WorldView::step`]; the cues it tells pilot 0 ([`EventBody::Told`]) are
/// presented on a copy of the match as the client's is
/// (`mercs_netclient::told::present`, its per-step lists emptied first).
/// The presented blows must weigh what the server's do, the presented jolts
/// be the server's projectile jolts, the dips the server's; at most two
/// blows told a step.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn his_blows_jolts_and_dips_told_are_the_servers() {
    use mercs_net::msg::Cue;
    use mercs_server::world_view::{EventBody, WorldView};
    use mercs_sim::mission_runtime::JoltCause;
    let bytes = archive();
    let settings = mercs_server::match_settings(&bytes, "lut4scn1", "cat00std", Ruleset::ENHANCED)
        .expect("the configuration");
    let mut session = mercs_session::net_game::assemble_pilots(&bytes, &settings, 2)
        .expect("the match assembles")
        .session;
    let mut copy = mercs_session::net_game::assemble_pilots(&bytes, &settings, 2)
        .expect("the match assembles")
        .session
        .runtime;
    let mut world = WorldView::default();
    let idle = vec![ActionState::default(); 2];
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
    // Every AI actor 250 m round pilot 0; pilot 1 120 m off, facing him.
    let centre = session.runtime.pilots[0].mech.position;
    let alive: Vec<usize> = (0..session.runtime.ai.len())
        .filter(|&s| !session.runtime.ai[s].mech.destroyed)
        .collect();
    let place = |runtime: &mut mercs_sim::mission_runtime::MissionRuntime, dx: f32, dz: f32| {
        let (x, z) = (centre.x + dx, centre.z + dz);
        let y = runtime.support.height_at(x, z, centre.y + 5_000.0);
        mercs_sim::movement::Vector3 { x, y, z }
    };
    for (n, &slot) in alive.iter().enumerate() {
        let angle = (n as f32 * 360.0 / alive.len() as f32 + 30.0).to_radians();
        let at = place(
            &mut session.runtime,
            angle.sin() * 25_000.0,
            angle.cos() * 25_000.0,
        );
        let m = &mut session.runtime.ai[slot].mech;
        m.position = at;
        m.integrated_position = at;
    }
    let at = place(&mut session.runtime, 12_000.0, 0.0);
    {
        let m = &mut session.runtime.pilots[1].mech;
        m.position = at;
        m.integrated_position = at;
        m.heading_degrees = -90.0;
    }
    // His centre torso's front armour struck off, so that a blow on it
    // asks for the palette dip.
    let armour = session.runtime.pilots[0].mech.sections[2].front_armor;
    assert!(
        session
            .runtime
            .strike_player(0, BodyLocation::CenterTorso, armour + 1.0),
        "the blow lands"
    );
    // The dips before the watch (none, as a rule), the copy's too.
    let dips_before = session.runtime.pilots[0].palette_dips;
    copy.pilots[0].palette_dips = dips_before;
    let mut run = ToldRun::default();
    for t in 0..6_000u32 {
        let mut inputs = idle.clone();
        inputs[1].fire_all = t % 2 == 0;
        let events = world.step(&mut session, &inputs);
        let his = &session.runtime.pilots[0];
        run.blows += his.hits.len() as u64;
        run.heat_only += his.hits.iter().filter(|h| h.damage <= 0.0).count() as u64;
        let jolts: Vec<_> = his
            .jolts
            .iter()
            .filter(|j| j.cause == JoltCause::Projectile)
            .copied()
            .collect();
        run.jolts += jolts.len() as u64;
        run.dips = his.palette_dips;
        // The copy, as the client presents it.
        copy.pilots[0].hits.clear();
        copy.pilots[0].jolts.clear();
        let mut hit_cues = 0;
        for e in &events {
            let EventBody::Told { pilot, cue, .. } = *e else {
                continue;
            };
            if pilot != 0 {
                run.to_the_shooter += 1;
                continue;
            }
            match cue {
                Cue::Hit { .. } => hit_cues += 1,
                Cue::Jolt { .. } => run.jolt_cues += 1,
                Cue::Dip { .. } => run.dip_cues += 1,
                Cue::Sound { .. } | Cue::Line { .. } | Cue::Spoken { .. } => {}
            }
            mercs_netclient::told::present(&mut copy, &cue);
        }
        run.hit_cues += hit_cues as u64;
        run.most_a_step = run.most_a_step.max(hit_cues);
        let (served, shown) = (weigh(&his.hits), weigh(&copy.pilots[0].hits));
        let near = |a: f32, b: f32| (a - b).abs() <= 1e-4 * a.abs().max(1.0);
        if !near(served.0, shown.0) || !near(served.1, shown.1) {
            run.weighed_otherwise += 1;
        }
        if copy.pilots[0].jolts != jolts {
            run.jolted_otherwise += 1;
        }
    }
    run.dips_presented = copy.pilots[0].palette_dips;
    println!("told over 6000 ticks: {run:?}");
    // The control: the fight has blows and jolts to tell.
    assert!(run.blows > 0, "the server dealt him blows");
    assert!(run.jolts > 0, "projectiles jolted him");
    assert!(run.dips > dips_before, "a blow dipped the palette");
    assert_eq!(
        run.weighed_otherwise, 0,
        "the presented blows weigh the server's"
    );
    assert_eq!(
        run.jolted_otherwise, 0,
        "the presented jolts are the server's"
    );
    assert_eq!(run.jolt_cues, run.jolts);
    assert_eq!(u64::from(run.dips - dips_before), run.dip_cues);
    assert_eq!(run.dips_presented, run.dips);
    assert!(run.most_a_step <= 2, "at most two blows told a step");
    assert!(run.hit_cues <= run.blows - run.heat_only);
}

/// What [`his_told_sounds_lines_and_locks_are_the_servers`] counted.
#[derive(Debug, Default)]
struct SaidRun {
    /// The told cues to pilot 0: sounds by resource, lines by line,
    /// announcements.
    sounds: std::collections::BTreeMap<i32, u32>,
    lines: std::collections::BTreeMap<u16, u32>,
    spoken: u64,
    /// The steps whose told sounds or lines are not those the server asked
    /// for him that `told_sound` and `told_line` name, in order.
    told_otherwise: u64,
    /// The steps whose copy, after the told cues were presented, asked
    /// for other sounds or posted other lines than those told.
    presented_otherwise: u64,
    /// The steps an AI held its lock on him, and those whose picture named
    /// other AI actors in his own status than the server's.
    locked_steps: u64,
    named_otherwise: u64,
    /// His shots that the victim's death credited to him.
    killed: bool,
}

/// **The sounds, lines and locks only the server makes, told** (ADR 0117,
/// protocol 13): `lut4scn1`, two pilots; pilot 1 120 m behind pilot 0
/// firing all he has and every AI actor 250 m round him, as the blows'
/// test has it; his left torso's armour left one point, so the next blow
/// breaches it; and one AI actor weakened 60 m before him
/// (`WorldView::weaken`) while he fires all he has, so his shot kills it
/// and his computer says so. Every step, the sounds and lines told pilot
/// 0 must be those the server asked for him that `told::told_sound` and
/// `told::told_line` name, presented on a copy as they were asked; an AI
/// made to hold a lock on him, and every lock the match makes, must be
/// named in his own status (`OwnStatus::locked_on_by`).
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn his_told_sounds_lines_and_locks_are_the_servers() {
    use mercs_net::msg::Cue;
    use mercs_netclient::told;
    use mercs_server::world_view::{EventBody, WorldView};
    let bytes = archive();
    let settings = mercs_server::match_settings(&bytes, "lut4scn1", "cat00std", Ruleset::ENHANCED)
        .expect("the configuration");
    let mut session = mercs_session::net_game::assemble_pilots(&bytes, &settings, 2)
        .expect("the match assembles")
        .session;
    let mut copy = mercs_session::net_game::assemble_pilots(&bytes, &settings, 2)
        .expect("the match assembles")
        .session
        .runtime;
    let mut world = WorldView::default();
    let idle = vec![ActionState::default(); 2];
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
    let centre = session.runtime.pilots[0].mech.position;
    let alive: Vec<usize> = (0..session.runtime.ai.len())
        .filter(|&s| !session.runtime.ai[s].mech.destroyed)
        .collect();
    assert!(alive.len() >= 2, "two AI actors to work with");
    let place = |runtime: &mut mercs_sim::mission_runtime::MissionRuntime, dx: f32, dz: f32| {
        let (x, z) = (centre.x + dx, centre.z + dz);
        let y = runtime.support.height_at(x, z, centre.y + 5_000.0);
        mercs_sim::movement::Vector3 { x, y, z }
    };
    let id_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime, slot: usize| {
        runtime
            .actor_handles
            .get(runtime.ai[slot].actor_index)
            .copied()
            .flatten()
            .map(|h| u32::from(h.0))
            .expect("a handle")
    };
    // The victim 60 m before him (he faces -x), the rest 250 m round him.
    let victim = alive[0];
    for (n, &slot) in alive.iter().enumerate() {
        let at = if slot == victim {
            place(&mut session.runtime, -6_000.0, 0.0)
        } else {
            let angle = (n as f32 * 360.0 / alive.len() as f32 + 30.0).to_radians();
            place(
                &mut session.runtime,
                angle.sin() * 25_000.0,
                angle.cos() * 25_000.0,
            )
        };
        let m = &mut session.runtime.ai[slot].mech;
        m.position = at;
        m.integrated_position = at;
    }
    session.runtime.pilots[0].mech.heading_degrees = -90.0;
    let at = place(&mut session.runtime, 12_000.0, 0.0);
    {
        let m = &mut session.runtime.pilots[1].mech;
        m.position = at;
        m.integrated_position = at;
        m.heading_degrees = -90.0;
    }
    let victim_id = id_of(&session.runtime, victim);
    assert!(world.weaken(&mut session, victim_id), "the victim weakened");
    // His left torso's armour down to a point: the next blow breaches it.
    let armour = session.runtime.pilots[0].mech.sections[1].front_armor;
    assert!(
        session
            .runtime
            .strike_player(0, BodyLocation::LeftTorso, armour - 1.0),
        "the blow lands"
    );
    // **An AI made to hold its lock on him** is named in his status, and
    // no other.
    let his_id = session.runtime.shot_source(0);
    let own = |world: &WorldView, session: &mercs_session::Session| {
        world.picture(session).actors[&his_id]
            .private
            .clone()
            .expect("his own status")
    };
    let locker = alive[1];
    let unlocked = own(&world, &session).locked_on_by;
    session.runtime.ai[locker].missile_locked = true;
    session.runtime.ai[locker].rules.targets.persistent = u16::try_from(his_id).expect("an id");
    let locked = own(&world, &session).locked_on_by;
    session.runtime.ai[locker].missile_locked = false;
    assert!(unlocked.is_empty(), "no lock at first: {unlocked:?}");
    assert_eq!(locked, vec![id_of(&session.runtime, locker)]);
    // The fight.
    let mut run = SaidRun::default();
    for t in 0..6_000u32 {
        let mut inputs = idle.clone();
        inputs[0].fire_all = t % 2 == 0;
        inputs[1].fire_all = t % 2 == 0;
        let events = world.step(&mut session, &inputs);
        let runtime = &session.runtime;
        let his = runtime.pilots[0].mech.position;
        let asked: Vec<i32> = runtime
            .sounds_of(0)
            .iter()
            .filter(|r| told::told_sound(r, his))
            .map(|r| r.resource)
            .collect();
        let posted: Vec<usize> = runtime
            .messages_of(0)
            .iter()
            .filter(|m| told::told_line(m.line))
            .map(|m| m.line)
            .collect();
        if posted.iter().any(|&l| {
            l == mercs_sim::messages::computer::ENEMY_MECH_DESTROYED
                || l == mercs_sim::messages::computer::ENEMY_VEHICLE_DESTROYED
        }) {
            run.killed = true;
        }
        // The copy, as the client presents it: his Mech the server's (the
        // client's is his prediction's), its lists emptied first.
        copy.pilots[0].mech = runtime.pilots[0].mech.clone();
        copy.sounds.clear();
        copy.spoken.clear();
        copy.messages.clear();
        let (mut sounds, mut lines) = (Vec::new(), Vec::new());
        for e in &events {
            let EventBody::Told { pilot: 0, cue, .. } = *e else {
                continue;
            };
            match cue {
                Cue::Sound { resource, .. } => {
                    sounds.push(resource);
                    *run.sounds.entry(resource).or_default() += 1;
                }
                Cue::Line { line, .. } => {
                    lines.push(usize::from(line));
                    *run.lines.entry(line).or_default() += 1;
                }
                Cue::Spoken { .. } => run.spoken += 1,
                _ => {}
            }
            told::present(&mut copy, &cue);
        }
        if sounds != asked || lines != posted {
            run.told_otherwise += 1;
        }
        // A line's clip goes on the copy's spoken list, not its sounds.
        let heard: Vec<i32> = copy.sounds.iter().map(|r| r.resource).collect();
        let said: Vec<usize> = copy.messages.iter().map(|m| m.line).collect();
        if heard != asked || said != posted {
            run.presented_otherwise += 1;
        }
        // Every lock the match makes on him, named in his status.
        let held: Vec<u32> = runtime.ai_locked_on(0).map(|s| id_of(runtime, s)).collect();
        if !held.is_empty() {
            run.locked_steps += 1;
        }
        if own(&world, &session).locked_on_by != held {
            run.named_otherwise += 1;
        }
    }
    println!("said over 6000 ticks: {run:?}");
    assert!(
        run.sounds.contains_key(&mercs_sim::audio::BREACH_SOUND),
        "his breach was told"
    );
    assert!(
        run.killed,
        "his shot killed the victim and his computer said so"
    );
    assert!(!run.lines.is_empty(), "the kill's line was told");
    assert_eq!(run.told_otherwise, 0, "the told are the server's");
    assert_eq!(run.presented_otherwise, 0, "the presented are the told");
    assert_eq!(run.named_otherwise, 0, "every lock on him named");
}
