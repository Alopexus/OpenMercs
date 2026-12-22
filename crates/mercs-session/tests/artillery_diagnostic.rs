// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "instruments")]
// An instrument (item 27, Batch 5): out of the suite, behind the crate's
// `instruments` feature; run it with `--features instruments -- --ignored`.
//! **The artillery on Crystal Storm**, measured a second at a time.
//!
//! The tester's report: on `mcc3scn1` (and its alternative `mcc6scn1`) the
//! artillery pieces often delay engaging the assault lance after the player
//! has found it, or fire at a thin rate. This flies the scene headless, the
//! player standing or put at a named place at a named second, and prints:
//!
//! - `CENSUS`: every AI actor, its chassis, group, place, state, pilot
//!   record and weapons; the stars' objectives.
//! - `EVENT`: every objective and star change, and every change of an
//!   emplacement's AI state or target, by tick.
//! - `SEC`: one line a second per emplacement: its state, its target and
//!   the range to it, its trigger counted by what decided it over the second
//!   ([`FireGateTrace`]), the cycles it opened, the rounds left.
//!
//! Levers (each read here, echoed in the `CASE` line):
//!
//! - `MERCS_ART_SCENE` (`mcc3scn1`), `MERCS_ART_SECONDS` (300).
//! - `MERCS_ART_CASE`: `enhanced` (the default), `classic`,
//!   `rest-before` (Enhanced with `RULE` 110 back to both builds' height),
//!   `lof-off` (Enhanced with the line-of-fire rule off).
//! - `MERCS_ART_PLAYER=<seconds>@<x>,<z>`: put the player there at that
//!   second (on the ground under it), and leave him standing.
//! - `MERCS_ART_FOUND=<star>.<objective>` (`0.2`): the objective whose
//!   success is "the lance found".
//! - `MERCS_ART_GROUP` (5): the group measured where the scene places no
//!   emplacement.
//! - `MERCS_ART_TARGET_AIM=legs|torso`: `RULE` 141 against the case's.
//!
//! ```text
//! cargo test --release -p mercs-session --features instruments --test artillery_diagnostic -- --ignored --nocapture
//! ```

use mercs_campaign::ruleset::{ActorRest, AiLineOfFire, Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::mission_runtime::relief_ai::FireGateTrace;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::SlotPhase;

/// Ticks a second.
const SECOND: i32 = 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// The case's ruleset.
fn ruleset(case: &str) -> Ruleset {
    match case {
        "enhanced" => Ruleset::ENHANCED,
        "classic" => Ruleset::CLASSIC,
        "rest-before" => Ruleset {
            rules: Rules {
                actor_rest: ActorRest::Before,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        },
        "lof-off" => Ruleset {
            rules: Rules {
                ai_line_of_fire: AiLineOfFire::Ignored,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        },
        other => panic!("MERCS_ART_CASE={other}: enhanced, classic, rest-before or lof-off"),
    }
}

/// `scene` as a flight under `ruleset` starts it, and the actors' chassis.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> (MissionRuntime, Vec<String>) {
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
    (runtime, report.actor_chassis.clone())
}

fn weapon_name(slot: &mercs_sim::weapons::WeaponSlot) -> String {
    slot.mount
        .catalog_index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or("?".to_owned(), |e| e.name.to_owned())
}

fn state_name(state: i16) -> &'static str {
    [
        "idle",
        "avoid",
        "target",
        "attack",
        "flee",
        "follow",
        "recon",
        "patrol",
        "go-direct",
        "rest",
        "shutdown",
        "dead",
        "unassigned",
    ]
    .get(state as usize)
    .copied()
    .unwrap_or("?")
}

/// What a handle names: an actor's chassis and AI index, the player, or the
/// raw handle.
fn handle_name(runtime: &MissionRuntime, chassis: &[String], handle: u16) -> String {
    if handle == 0 {
        return "none".to_owned();
    }
    let h = TargetHandle(handle);
    if let Some(actor) = runtime
        .actor_handles
        .iter()
        .position(|held| *held == Some(h))
    {
        let name = chassis.get(actor).map_or("?", String::as_str);
        if let Some(ai) = runtime.ai.iter().position(|a| a.actor_index == actor) {
            return format!("{name}#ai{ai}");
        }
        if let Some(p) = runtime
            .pilots
            .iter()
            .position(|p| p.actor_index == Some(actor))
        {
            return format!("{name}#pilot{p}");
        }
        return format!("{name}#actor{actor}");
    }
    format!("0x{handle:04X}")
}

fn distance(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

fn rounds(mech: &mercs_sim::mech::MechState) -> i32 {
    mech.ammunition.iter().map(|b| b.rounds).sum::<i32>()
        + mech.ammunition_loads.iter().map(|l| l.rounds).sum::<i32>()
}

fn census(runtime: &MissionRuntime, chassis: &[String]) {
    let p = &runtime.pilots[0].mech;
    println!(
        "CENSUS player {} group {} at ({:.0}, {:.0}, {:.0})",
        runtime.pilots[0]
            .actor_index
            .and_then(|a| chassis.get(a))
            .map_or("?", String::as_str),
        runtime.pilots[0].group,
        p.position.x,
        p.position.y,
        p.position.z
    );
    for (i, a) in runtime.ai.iter().enumerate() {
        let weapons: Vec<String> = a
            .mech
            .slots
            .iter()
            .map(|s| {
                format!(
                    "{} {:.0}..{:.0} reach {:.0} recycle {} cadence {} heat {:.1} pick 1/{}{}",
                    weapon_name(s),
                    s.mount.class.minimum_range_units,
                    s.mount.class.maximum_range_units,
                    s.mount.class.range_units(),
                    s.mount.class.recycle_ticks,
                    s.mount.class.cadence_ticks,
                    s.mount.class.heat_per_shot,
                    s.mount.class.recycle_ticks
                        / mercs_sim::mission_runtime::AI_WEAPON_PREFERENCE_DIVISOR
                        + 1,
                    if s.mount.class.guided { " guided" } else { "" }
                )
            })
            .collect();
        println!(
            "CENSUS ai{i} {} class {} group {} at ({:.0}, {:.1}, {:.0}) state {} engage {} pilot {} (mode {}, heat tolerance {:.1}, leads {}) modulus {} far {} rounds {} [{}]",
            chassis.get(a.actor_index).map_or("?", String::as_str),
            a.mech.spec.actor_class,
            a.group,
            a.mech.position.x,
            a.mech.position.y,
            a.mech.position.z,
            state_name(a.rules.state),
            a.engage_at_will,
            a.config.pilot_index,
            mercs_sim::pilot::record(a.config.pilot_index).mode,
            mercs_sim::pilot::record(a.config.pilot_index).heat_tolerance(),
            runtime
                .ai_lead
                .leads(mercs_sim::pilot::record(a.config.pilot_index)),
            a.config.fire_decision_modulus,
            a.config.far_range,
            rounds(&a.mech),
            weapons.join(", ")
        );
    }
    for (s, star) in runtime.mission.spec.stars.iter().enumerate() {
        println!(
            "CENSUS star {s} group {} deadline {}",
            star.group_index, star.deadline_seconds
        );
        for (o, objective) in star.objectives.iter().enumerate() {
            println!(
                "CENSUS   objective {s}.{o} kind 0x{:X} visible {} {:?} deps {:?} {:?} control {:?} deadline {}",
                objective.kind_mask,
                objective.visible,
                objective.requirement,
                objective.dependency_mode,
                objective.dependencies,
                objective.control_target,
                objective.deadline_seconds
            );
            if let Some(bound) = runtime.bound.get(s).and_then(|b| b.get(o)) {
                let named: Vec<String> = bound
                    .handles()
                    .iter()
                    .map(|h| {
                        let at = runtime.world.position(*h).map_or("?".to_owned(), |p| {
                            format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z)
                        });
                        let radius = runtime
                            .world
                            .marker_radius(*h)
                            .map_or(String::new(), |r| format!(" r {r:.0}"));
                        format!("{} {at}{radius}", handle_name(runtime, chassis, h.0))
                    })
                    .collect();
                if !named.is_empty() {
                    println!("CENSUS     bound {}", named.join("; "));
                }
            }
        }
    }
}

/// One emplacement's second.
#[derive(Default, Clone)]
struct Second {
    opened: u32,
    fire_ticks: u32,
}

fn delta(now: &FireGateTrace, was: &FireGateTrace) -> FireGateTrace {
    FireGateTrace {
        asked: now.asked - was.asked,
        scheduled: now.scheduled - was.scheduled,
        not_due: now.not_due - was.not_due,
        draw_refused: now.draw_refused - was.draw_refused,
        bearing_out: now.bearing_out - was.bearing_out,
        elevation_out: now.elevation_out - was.elevation_out,
        granted: now.granted - was.granted,
        held_by_world: now.held_by_world - was.held_by_world,
        held_by_relief: now.held_by_relief - was.held_by_relief,
        passed: now.passed - was.passed,
        weapon_held: now.weapon_held - was.weapon_held,
        last_blocker: now.last_blocker,
        last_bearing: now.last_bearing,
        last_elevation: now.last_elevation,
    }
}

#[test]
#[ignore = "archive instrument"]
fn artillery_seconds() {
    let bytes = archive();
    let scene = var("MERCS_ART_SCENE").unwrap_or_else(|| "mcc3scn1".to_owned());
    let case = var("MERCS_ART_CASE").unwrap_or_else(|| "enhanced".to_owned());
    let seconds: i32 = var("MERCS_ART_SECONDS").map_or(300, |s| s.parse().expect("seconds"));
    let place: Option<(i32, f32, f32)> = var("MERCS_ART_PLAYER").map(|s| {
        let (at, xz) = s.split_once('@').expect("<seconds>@<x>,<z>");
        let (x, z) = xz.split_once(',').expect("<x>,<z>");
        (
            at.parse().expect("seconds"),
            x.parse().expect("x"),
            z.parse().expect("z"),
        )
    });
    println!("CASE scene {scene} case {case} seconds {seconds} player {place:?}");
    let (mut runtime, chassis) = mission(&bytes, &scene, ruleset(&case));
    runtime.relief_ai.fire_trace = Some(Vec::new());
    // `MERCS_ART_TARGET_AIM=legs|torso` sets `RULE` 141 against the case's.
    if let Some(aim) = var("MERCS_ART_TARGET_AIM") {
        runtime.target_aim = match aim.as_str() {
            "legs" => mercs_sim::target_aim::TargetAim::Legs,
            "torso" => mercs_sim::target_aim::TargetAim::Torso,
            other => panic!("MERCS_ART_TARGET_AIM={other}: legs or torso"),
        };
    }
    println!("CASE target aim {:?}", runtime.target_aim);
    census(&runtime, &chassis);

    // The pieces measured: the emplacements, or where the scene places none
    // (`mcc6scn1`'s are three `tanke`), `MERCS_ART_GROUP`'s actors (5).
    let mut guns: Vec<usize> = (0..runtime.ai.len())
        .filter(|&i| runtime.ai[i].mech.is_emplacement())
        .collect();
    if guns.is_empty() {
        let group: u8 = var("MERCS_ART_GROUP").map_or(5, |g| g.parse().expect("group"));
        guns = (0..runtime.ai.len())
            .filter(|&i| runtime.ai[i].group == group)
            .collect();
        println!("CASE no emplacement: group {group}'s actors measured, {guns:?}");
    }
    let idle = MechInput::default();
    let mut was_trace = vec![FireGateTrace::default(); runtime.ai.len()];
    let mut second = vec![Second::default(); runtime.ai.len()];
    let mut was_firing: Vec<Vec<bool>> = runtime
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
    let mut was_state: Vec<(i16, u16)> = runtime
        .ai
        .iter()
        .map(|a| (a.rules.state, a.rules.targets.working))
        .collect();
    let mut was_objectives: Vec<Vec<String>> = Vec::new();
    let mut was_stars: Vec<String> = Vec::new();
    let mut totals = vec![0u32; runtime.ai.len()];
    let found_objective: (usize, usize) = var("MERCS_ART_FOUND").map_or((0, 2), |s| {
        let (a, b) = s.split_once('.').expect("<star>.<objective>");
        (a.parse().expect("star"), b.parse().expect("objective"))
    });
    let mut found: Option<i32> = None;
    let mut first_after: Vec<Option<i32>> = vec![None; runtime.ai.len()];
    let mut minute_after: Vec<std::collections::BTreeMap<String, u32>> =
        vec![std::collections::BTreeMap::new(); runtime.ai.len()];
    let mut other_events = vec![0u32; runtime.ai.len()];
    let mut player_dead = false;
    let lance_groups: Vec<u8> = var("MERCS_ART_LANCE").map_or(vec![3, 4], |s| {
        s.split(',').map(|g| g.parse().expect("group")).collect()
    });
    let mut lance_minute = vec![0u32; runtime.ai.len()];
    for _ in 0..seconds * SECOND {
        let _ = runtime.step(&idle);
        let tick = runtime.tick;
        if tick == 2 {
            println!("CENSUS after the first steps:");
            census(&runtime, &chassis);
        }
        if let Some((at, x, z)) = place
            && tick == at * SECOND
        {
            let y = runtime.support.landing_ground(x, z, 1.0e6);
            runtime.pilots[0].mech.position = Vector3 { x, y, z };
            runtime.pilots[0].previous_position = runtime.pilots[0].mech.position;
            println!(
                "EVENT tick {tick} ({:.1} s) the player put at ({x:.0}, {y:.0}, {z:.0})",
                tick as f32 / 181.0
            );
        }
        // Objectives and stars.
        let objectives: Vec<Vec<String>> = runtime
            .mission
            .objectives
            .iter()
            .map(|o| o.iter().map(|s| format!("{:?}", s.status)).collect())
            .collect();
        if objectives != was_objectives {
            for (s, star) in objectives.iter().enumerate() {
                for (o, status) in star.iter().enumerate() {
                    let before = was_objectives.get(s).and_then(|w| w.get(o));
                    if before != Some(status) {
                        println!(
                            "EVENT tick {tick} ({:.1} s) objective {s}.{o} {} -> {status}",
                            tick as f32 / 181.0,
                            before.map_or("-", String::as_str)
                        );
                    }
                }
            }
            was_objectives = objectives;
            if found.is_none()
                && runtime
                    .mission
                    .objectives
                    .get(found_objective.0)
                    .and_then(|o| o.get(found_objective.1))
                    .is_some_and(|o| format!("{:?}", o.status) == "Succeeded")
            {
                found = Some(tick);
                println!(
                    "FOUND tick {tick} ({:.1} s): objective {}.{} succeeded",
                    tick as f32 / 181.0,
                    found_objective.0,
                    found_objective.1
                );
            }
        }
        let stars: Vec<String> = runtime
            .mission
            .stars
            .iter()
            .map(|s| format!("{:?}", s.status))
            .collect();
        if stars != was_stars {
            for (s, status) in stars.iter().enumerate() {
                let before = was_stars.get(s);
                if before != Some(status) {
                    println!(
                        "EVENT tick {tick} ({:.1} s) star {s} {} -> {status}",
                        tick as f32 / 181.0,
                        before.map_or("-", String::as_str)
                    );
                }
            }
            was_stars = stars;
        }
        // Every AI actor's state and target changes, the emplacements' and
        // the others' first engagement.
        for (i, a) in runtime.ai.iter().enumerate() {
            let now = (a.rules.state, a.rules.targets.working);
            if now != was_state[i] {
                let gun = guns.contains(&i);
                if !gun && now.0 != was_state[i].0 {
                    other_events[i] += 1;
                }
                if gun || (now.0 != was_state[i].0 && other_events[i] <= 8) {
                    println!(
                        "EVENT tick {tick} ({:.1} s) ai{i} {}{} {} -> {} target {} -> {}",
                        tick as f32 / 181.0,
                        chassis.get(a.actor_index).map_or("?", String::as_str),
                        if gun { " (gun)" } else { "" },
                        state_name(was_state[i].0),
                        state_name(now.0),
                        handle_name(&runtime, &chassis, was_state[i].1),
                        handle_name(&runtime, &chassis, now.1)
                    );
                }
                was_state[i] = now;
            }
            let firing: Vec<bool> = a
                .mech
                .slots
                .iter()
                .map(|s| s.phase == SlotPhase::Firing)
                .collect();
            for (k, f) in firing.iter().enumerate() {
                if *f && !was_firing[i].get(k).copied().unwrap_or(false) {
                    second[i].opened += 1;
                    totals[i] += 1;
                    if let Some(at) = found
                        && guns.contains(&i)
                    {
                        if first_after[i].is_none() {
                            first_after[i] = Some(tick);
                            println!(
                                "EVENT tick {tick} ({:.1} s) ai{i} first cycle after the find, {} s after it, {} at {}",
                                tick as f32 / 181.0,
                                (tick - at) as f32 / 181.0,
                                weapon_name(&a.mech.slots[k]),
                                handle_name(&runtime, &chassis, a.rules.targets.working)
                            );
                        }
                        if tick - at < 60 * SECOND {
                            *minute_after[i]
                                .entry(weapon_name(&a.mech.slots[k]))
                                .or_default() += 1;
                            // At the lance (groups 3 and 4) or at another.
                            let at_lance = runtime
                                .actor_handles
                                .iter()
                                .position(|h| *h == Some(TargetHandle(a.rules.targets.working)))
                                .and_then(|actor| {
                                    runtime.ai.iter().find(|o| o.actor_index == actor)
                                })
                                .is_some_and(|o| lance_groups.contains(&o.group));
                            if at_lance {
                                lance_minute[i] += 1;
                            }
                        }
                    }
                    if guns.contains(&i) && totals[i] == 1 {
                        println!(
                            "EVENT tick {tick} ({:.1} s) ai{i} first cycle, {}",
                            tick as f32 / 181.0,
                            weapon_name(&a.mech.slots[k])
                        );
                    }
                }
            }
            was_firing[i] = firing;
            if a.input.fire {
                second[i].fire_ticks += 1;
            }
        }
        if tick % SECOND == 0 {
            let traces = runtime.relief_ai.fire_trace.clone().unwrap_or_default();
            for &i in &guns {
                let a = &runtime.ai[i];
                let now = traces.get(i).copied().unwrap_or_default();
                let d = delta(&now, &was_trace[i]);
                was_trace[i] = now;
                let target = a.rules.targets.working;
                let range = runtime
                    .world
                    .position(TargetHandle(target))
                    .filter(|_| target != 0)
                    .map_or("-".to_owned(), |p| {
                        format!("{:.0}", distance(p, a.mech.position))
                    });
                let player = distance(runtime.pilots[0].mech.position, a.mech.position);
                println!(
                    "SEC {:>4} ai{i} {:<9} tgt {:<16} rng {:>6} player {:>6.0} asked {:>3} sched {} notdue {:>3} refused {} brg {} elv {} granted {} held {} relief {} passed {} wpnheld {} fire {:>3} opened {} rounds {} brgerr {:.1} elverr {:.1} blk {:?}{}",
                    tick / SECOND,
                    state_name(a.rules.state),
                    handle_name(&runtime, &chassis, target),
                    range,
                    player,
                    d.asked,
                    d.scheduled,
                    d.not_due,
                    d.draw_refused,
                    d.bearing_out,
                    d.elevation_out,
                    d.granted,
                    d.held_by_world,
                    d.held_by_relief,
                    d.passed,
                    d.weapon_held,
                    second[i].fire_ticks,
                    second[i].opened,
                    rounds(&a.mech),
                    d.last_bearing,
                    d.last_elevation,
                    d.last_blocker,
                    if a.mech.destroyed { " DESTROYED" } else { "" }
                );
            }
            for s in &mut second {
                *s = Second::default();
            }
            let others: Vec<String> = runtime
                .ai
                .iter()
                .enumerate()
                .filter(|(i, _)| !guns.contains(i))
                .map(|(i, a)| {
                    format!(
                        "ai{i} {} {} ({:.0}, {:.0}, {:.0}) tgt {}{}",
                        chassis.get(a.actor_index).map_or("?", String::as_str),
                        state_name(a.rules.state),
                        a.mech.position.x,
                        a.mech.position.y,
                        a.mech.position.z,
                        handle_name(&runtime, &chassis, a.rules.targets.working),
                        if a.mech.destroyed { " DESTROYED" } else { "" }
                    )
                })
                .collect();
            let p = runtime.pilots[0].mech.position;
            println!(
                "OTHERS {:>4} player ({:.0}, {:.0}, {:.0}) | {}",
                tick / SECOND,
                p.x,
                p.y,
                p.z,
                others.join(" | ")
            );
        }
        // The fight goes on without him: the artillery's is not his.
        if runtime.pilots[0].mech.destroyed && !player_dead {
            player_dead = true;
            println!(
                "EVENT tick {tick} ({:.1} s) the player destroyed",
                tick as f32 / 181.0
            );
        }
    }
    for &i in &guns {
        println!("TOTAL ai{i} cycles {}", totals[i]);
    }
    for (i, n) in other_events.iter().enumerate() {
        if *n > 8 {
            println!("TOTAL ai{i} {n} state changes, the first 8 printed");
        }
    }
    match found {
        None => println!("RESULT {scene} {case}: the find never happened"),
        Some(at) => {
            for &i in &guns {
                let by: Vec<String> = minute_after[i]
                    .iter()
                    .map(|(w, n)| format!("{w} {n}"))
                    .collect();
                println!(
                    "RESULT {scene} {case} ai{i}: find at {:.1} s, first cycle {} , the minute after [{}] = {}, at the lance {}",
                    at as f32 / 181.0,
                    first_after[i].map_or("none".to_owned(), |t| format!(
                        "+{:.1} s",
                        (t - at) as f32 / 181.0
                    )),
                    by.join(", "),
                    minute_after[i].values().sum::<u32>(),
                    lance_minute[i]
                );
            }
        }
    }
}
