// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **How close an attacking AI Mech comes to its target** (lane
//! `wr6-d-kitfox`, a diagnosis: the owner saw sig2scn1's Kit Fox walk
//! straight into his Atlas). A measure, not a gate; nothing here changes the
//! simulation except the counterfactual lever below, which acts on the test's
//! own runtime between steps.
//!
//! - `kf_census`: a scene's AI actors (`MERCS_KF_SCENE`, default sig2scn1):
//!   chassis, tonnage, torso-pan limit, pilot record, skill, weapons with
//!   their ranges.
//! - `kf_series`: the same scene flown with the player standing, a line a
//!   fifth of a second for each AI slot in `MERCS_KF_SERIES` (comma list):
//!   distance to its working target, rule state, manoeuvre, throttle, speed,
//!   heading against the bearing to the target, torso pan against its limit,
//!   weapons opening.
//! - `kf_reach`: every mission scene (or `MERCS_KF_SCENES`) flown with the
//!   player standing for `MERCS_KF_MINUTES` (default 6): per AI Mech in
//!   `attack` against an actor, its least distance, its time inside 30 m and
//!   its longest stretch there, by manoeuvre arm, and its ticks in contact.
//!
//! `MERCS_KF_NOCHARGE=1`: after every step, an AI actor running manoeuvre 8
//! (the charge) or 10 (the unstick) is put on manoeuvre 0 instead and a
//! pending unstick request is cleared: the charge taken away, all else kept.
//!
//! ```text
//! cargo test --release -p mercs-session --test kitfox_closing -- --ignored --nocapture
//! ```

use std::collections::BTreeMap;

use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::weapons::SlotPhase;

const SECOND: f32 = 181.0;
const CLOSE: f32 = 3000.0;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn ruleset() -> Ruleset {
    match std::env::var("MERCS_KF_PRESET").as_deref() {
        Ok("classic") => Ruleset::CLASSIC,
        _ => Ruleset::ENHANCED,
    }
}

struct Flight {
    runtime: MissionRuntime,
    chassis: Vec<String>,
    configurations: Vec<String>,
}

fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Flight {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec![scene.to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &None,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    // **The backoff a measure flies** (`MERCS_KF_BACKOFF`, lane backdelay):
    // `forward` the rule before 124, `at-once` 124 as built, `cycle` 130;
    // the preset's otherwise.
    if let Ok(word) = std::env::var("MERCS_KF_BACKOFF") {
        use mercs_sim::ai_backoff::AiBackoff;
        runtime.ai_backoff = match word.trim() {
            "forward" => AiBackoff::Forward,
            "at-once" => AiBackoff::Reverse,
            _ => AiBackoff::Cycle,
        };
    }
    Flight {
        runtime,
        chassis: report.actor_chassis.clone(),
        configurations: report.actor_configurations.clone(),
    }
}

fn scenes(bytes: &[u8]) -> Vec<String> {
    let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
    let mut scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    scenes.sort();
    scenes
}

fn no_charge() -> bool {
    std::env::var("MERCS_KF_NOCHARGE").is_ok_and(|v| v.trim() == "1")
}

/// The counterfactual: the charge and the unstick taken away.
fn take_the_charge_away(runtime: &mut MissionRuntime) {
    for actor in &mut runtime.ai {
        if matches!(actor.manoeuvre.current, 8 | 10) {
            actor.manoeuvre.current = 0;
            actor.manoeuvre.reverse_direction = false;
        }
        if actor.manoeuvre.request == 10 {
            actor.manoeuvre.request = 0;
        }
    }
}

fn weapon_name(slot: &mercs_sim::weapons::WeaponSlot) -> String {
    slot.mount
        .catalog_index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or("?".to_owned(), |e| e.name.to_owned())
}

fn name_of(flight: &Flight, ai: usize) -> String {
    let index = flight.runtime.ai[ai].actor_index;
    format!(
        "{}/{}",
        flight.chassis.get(index).cloned().unwrap_or_default(),
        flight
            .configurations
            .get(index)
            .cloned()
            .unwrap_or_default()
    )
}

/// What AI `ai`'s working target is: `player`, `ai N`, or `other`, and its
/// position.
fn target_of(
    runtime: &MissionRuntime,
    ai: usize,
) -> Option<(String, mercs_sim::movement::Vector3)> {
    let handle = runtime.ai[ai].manoeuvre.target?;
    let q = runtime.world.position(handle)?;
    let near = |p: mercs_sim::movement::Vector3| (p.x - q.x).hypot(p.z - q.z) < 1.0;
    if near(runtime.pilots[0].mech.position) {
        return Some(("player".to_owned(), q));
    }
    for (j, other) in runtime.ai.iter().enumerate() {
        if j != ai && near(other.mech.position) {
            return Some((format!("ai {j}"), q));
        }
    }
    Some(("other".to_owned(), q))
}

fn off_bearing(bearing: f32, heading: f32) -> f32 {
    (bearing - heading + 540.0).rem_euclid(360.0) - 180.0
}

#[test]
#[ignore = "archive measure"]
fn kf_census() {
    let bytes = archive();
    let scene = std::env::var("MERCS_KF_SCENE").unwrap_or_else(|_| "sig2scn1".to_owned());
    let flight = mission(&bytes, &scene, ruleset());
    let r = &flight.runtime;
    let p = r.pilots[0].mech.position;
    println!(
        "CENSUS {scene}: player at ({:.0}, {:.0}) tonnage {} torso limit {:.1}",
        p.x, p.z, r.pilots[0].mech.spec.tonnage, r.pilots[0].mech.spec.torso_pan_limit_degrees
    );
    for (i, a) in r.ai.iter().enumerate() {
        let spec = &a.mech.spec;
        let weapons: Vec<String> = a
            .mech
            .slots
            .iter()
            .map(|s| {
                format!(
                    "{}[{:.0}-{:.0} m]",
                    weapon_name(s),
                    s.mount.class.minimum_range_units / 100.0,
                    s.mount.class.maximum_range_units / 100.0
                )
            })
            .collect();
        println!(
            "CENSUS {scene} ai {i} {} group {} class {} {} t movement {} torso limit {:.1} radius {:.0} pilot record {} skill {} preset {} at ({:.0}, {:.0}) {:.0} m from the player; weapons {}",
            name_of(&flight, i),
            a.group,
            spec.actor_class,
            spec.tonnage,
            spec.movement,
            spec.torso_pan_limit_degrees,
            spec.collision_radius,
            a.config.pilot_index,
            a.config.skill,
            a.config.behaviour_preset,
            a.mech.position.x,
            a.mech.position.z,
            (a.mech.position.x - p.x).hypot(a.mech.position.z - p.z) / 100.0,
            weapons.join(" ")
        );
    }
}

#[test]
#[ignore = "archive measure"]
fn kf_series() {
    let bytes = archive();
    let scene = std::env::var("MERCS_KF_SCENE").unwrap_or_else(|_| "sig2scn1".to_owned());
    let slots: Vec<usize> = std::env::var("MERCS_KF_SERIES")
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let minutes: f32 = std::env::var("MERCS_KF_MINUTES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6.0);
    let mut flight = mission(&bytes, &scene, ruleset());
    let idle = MechInput::default();
    let charge_off = no_charge();
    let mut was: Vec<Vec<bool>> = flight
        .runtime
        .ai
        .iter()
        .map(|a| {
            a.mech
                .slots
                .iter()
                .map(|s| s.phase == SlotPhase::Firing)
                .collect()
        })
        .collect();
    let mut opened: Vec<Vec<String>> = vec![Vec::new(); flight.runtime.ai.len()];
    let end = (minutes * 60.0 * SECOND) as i32;
    while flight.runtime.tick < end && !flight.runtime.pilots[0].mech.destroyed {
        let _ = flight.runtime.step(&idle);
        if charge_off {
            take_the_charge_away(&mut flight.runtime);
        }
        let tick = flight.runtime.tick;
        for &i in &slots {
            let Some(a) = flight.runtime.ai.get(i) else {
                continue;
            };
            for (k, s) in a.mech.slots.iter().enumerate() {
                let now = s.phase == SlotPhase::Firing;
                if now && !was[i][k] {
                    opened[i].push(weapon_name(s));
                }
                was[i][k] = now;
            }
        }
        if tick % 36 != 0 {
            continue;
        }
        for &i in &slots {
            let r = &flight.runtime;
            let Some(a) = r.ai.get(i) else { continue };
            if a.mech.destroyed {
                continue;
            }
            let pl = r.pilots[0].mech.position;
            let to_player = (pl.x - a.mech.position.x).hypot(pl.z - a.mech.position.z) / 100.0;
            let (kind, dist, off) = match target_of(r, i) {
                Some((kind, q)) => {
                    let (dx, dz) = (q.x - a.mech.position.x, q.z - a.mech.position.z);
                    let b = dx.atan2(dz).to_degrees();
                    (
                        kind,
                        format!("{:.1}", dx.hypot(dz) / 100.0),
                        format!("{:.0}", off_bearing(b, a.mech.heading_degrees)),
                    )
                }
                None => ("none".to_owned(), "-".to_owned(), "-".to_owned()),
            };
            let speed = a.mech.motion_x.velocity.hypot(a.mech.motion_z.velocity);
            println!(
                "SERIES {:.1} ai {i} target {kind} dist {dist} to_player {to_player:.1} state {} man {} req {} throttle {:.4} speed {:.2} off_heading {off} torso {:.1}/{:.1} contact {} fired [{}]",
                tick as f32 / SECOND,
                a.rules.state,
                a.manoeuvre.current,
                a.manoeuvre.request,
                a.input.throttle,
                speed,
                a.mech.torso_pan_ramp.current,
                a.mech.spec.torso_pan_limit_degrees,
                a.collision.collided(),
                opened[i].join(" ")
            );
            opened[i].clear();
        }
    }
    println!(
        "SERIES end at {:.1} s, player destroyed {}",
        flight.runtime.tick as f32 / SECOND,
        flight.runtime.pilots[0].mech.destroyed
    );
}

#[derive(Default)]
struct Reach {
    attack_ticks: u32,
    least: f32,
    inside: u32,
    run: u32,
    longest: u32,
    by_arm: BTreeMap<i16, u32>,
    contact: u32,
    on_player_inside: u32,
}

#[test]
#[ignore = "archive measure"]
fn kf_reach() {
    let bytes = archive();
    let only: Option<Vec<String>> = std::env::var("MERCS_KF_SCENES")
        .ok()
        .map(|s| s.split(',').map(str::to_owned).collect());
    let minutes: f32 = std::env::var("MERCS_KF_MINUTES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6.0);
    let end = (minutes * 60.0 * SECOND) as i32;
    let charge_off = no_charge();
    let idle = MechInput::default();
    let mut scenes_with = 0;
    let mut scenes_flown = 0;
    for scene in scenes(&bytes) {
        if only.as_ref().is_some_and(|o| !o.contains(&scene)) {
            continue;
        }
        let mut flight = mission(&bytes, &scene, ruleset());
        scenes_flown += 1;
        let n = flight.runtime.ai.len();
        let mut reach: Vec<Reach> = (0..n)
            .map(|_| Reach {
                least: f32::INFINITY,
                ..Reach::default()
            })
            .collect();
        // Updates each actor held the manoeuvre's reverse byte (lane
        // backdelay's census of the actors with no walk cycle).
        let mut byte_held = vec![0_u32; n];
        while flight.runtime.tick < end && !flight.runtime.pilots[0].mech.destroyed {
            let _ = flight.runtime.step(&idle);
            if charge_off {
                take_the_charge_away(&mut flight.runtime);
            }
            let r = &flight.runtime;
            for (i, held) in byte_held.iter_mut().enumerate() {
                if r.ai[i].manoeuvre.reverse_direction && !r.ai[i].mech.destroyed {
                    *held += 1;
                }
            }
            for (i, m) in reach.iter_mut().enumerate() {
                let a = &r.ai[i];
                let attacking =
                    a.mech.spec.actor_class == 1 && !a.mech.destroyed && a.rules.state == 3;
                let target = if attacking { target_of(r, i) } else { None };
                let Some((kind, q)) = target.filter(|(k, _)| k != "other") else {
                    if m.run > 0 {
                        m.longest = m.longest.max(m.run);
                        m.run = 0;
                    }
                    continue;
                };
                m.attack_ticks += 1;
                let d = (q.x - a.mech.position.x).hypot(q.z - a.mech.position.z);
                m.least = m.least.min(d);
                if a.collision.collided() {
                    m.contact += 1;
                }
                if d < CLOSE {
                    m.inside += 1;
                    m.run += 1;
                    *m.by_arm.entry(a.manoeuvre.current).or_default() += 1;
                    if kind == "player" {
                        m.on_player_inside += 1;
                    }
                } else if m.run > 0 {
                    m.longest = m.longest.max(m.run);
                    m.run = 0;
                }
            }
        }
        for (i, &held) in byte_held.iter().enumerate() {
            if held > 0 {
                let mech = &flight.runtime.ai[i].mech;
                println!(
                    "BYTE {scene} ai {i} {} class {} cycle {} held {:.1} s",
                    name_of(&flight, i),
                    mech.spec.actor_class,
                    mech.gait_cycle.is_some(),
                    held as f32 / SECOND
                );
            }
        }
        let mut long = 0;
        let mut mechs = 0;
        for (i, m) in reach.iter_mut().enumerate() {
            m.longest = m.longest.max(m.run);
            if m.attack_ticks == 0 {
                continue;
            }
            mechs += 1;
            if m.longest as f32 / SECOND >= 3.0 {
                long += 1;
            }
            let arms: Vec<String> = m
                .by_arm
                .iter()
                .map(|(arm, t)| format!("{arm}:{:.1}", *t as f32 / SECOND))
                .collect();
            println!(
                "REACH {scene} ai {i} {} {} t limit {:.0}: attacking an actor {:.1} s, least {:.1} m, inside 30 m {:.1} s (on the player {:.1} s), longest {:.1} s, by arm [{}], contact {:.1} s",
                name_of(&flight, i),
                flight.runtime.ai[i].mech.spec.tonnage,
                flight.runtime.ai[i].mech.spec.torso_pan_limit_degrees,
                m.attack_ticks as f32 / SECOND,
                m.least / 100.0,
                m.inside as f32 / SECOND,
                m.on_player_inside as f32 / SECOND,
                m.longest as f32 / SECOND,
                arms.join(" "),
                m.contact as f32 / SECOND
            );
        }
        if long > 0 {
            scenes_with += 1;
        }
        println!(
            "SCENE {scene}: flown {:.1} s, player destroyed {}, AI Mechs attacking an actor {mechs}, of them inside 30 m for 3 s or more at a stretch {long}",
            flight.runtime.tick as f32 / SECOND,
            flight.runtime.pilots[0].mech.destroyed
        );
    }
    println!(
        "TOTAL scenes with an AI Mech inside 30 m of its target for 3 s or more at a stretch: {scenes_with} of {scenes_flown}"
    );
}
