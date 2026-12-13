//! **spa2's last two fighters at the station** (wave 5, G11; the owner's
//! Q10 of stage 8).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration spa2_fighters:: -- --ignored --nocapture
//! ```
//!
//! `spa2scn1` flown with the player standing at his spawn, the two fighters
//! (`SPA2ENS4`, slots 3 and 4) traced from their release: their rule state,
//! manoeuvre and target, each blow that reaches them and from whom, their
//! deaths and who is credited, and the mission's records as they move.

use std::collections::BTreeMap;

use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::actor_gravity::ActorGravity;
use mercs_sim::actor_pair_frame::PairFrame;
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::formation::FormationFrame;
use mercs_sim::manoeuvre_gate::ManoeuvreGate;
use mercs_sim::mech::MechInput;
use mercs_sim::mission::Status;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::spa2_repairs::Spa2Repairs;

use crate::common::{archive, stand_ins};
use crate::spa2_drop::catalog;

/// spa2's `VIEW` far, the distance the client hands the fly-on.
const VIEW_FAR: f32 = 200_000.0;

/// The two fighters' AI slots.
const FIGHTERS: [usize; 2] = [3, 4];

/// A handle as a reader names it.
fn name(handle: Option<TargetHandle>, statics: &BTreeMap<u16, String>) -> String {
    match handle {
        None => "none".to_owned(),
        Some(handle) => match handle.family() {
            Some(TargetFamily::Actor) => format!("actor {}", handle.slot()),
            Some(TargetFamily::NavigationMarker) => format!("marker {}", handle.slot()),
            Some(TargetFamily::StaticWorldObject) => format!(
                "static {} ({})",
                handle.slot(),
                statics.get(&handle.0).map_or("?", String::as_str)
            ),
            None => format!("handle 0x{:04x}", handle.0),
        },
    }
}

fn durability(runtime: &MissionRuntime, slot: usize) -> f32 {
    runtime.ai[slot]
        .mech
        .sections
        .iter()
        .map(|s| s.front_armor + s.rear_armor + s.internal)
        .sum()
}

/// Per fighter, the last tick's rule state, manoeuvre, target, collision
/// count and durability.
type Last = (i16, i16, Option<TargetHandle>, i32, f32);

/// What one flight of spa2 showed of its fighters.
#[derive(Debug, Default)]
struct Seen {
    /// Each fighter's death tick and who it is credited to.
    died: [Option<i32>; 2],
    killer: [Option<Option<u32>>; 2],
    /// Every manoeuvre each fighter ran.
    manoeuvres: [std::collections::BTreeSet<i16>; 2],
    /// The tick group 0's record 1, "Defend Command Center", succeeded.
    defended: Option<i32>,
    /// The tick group 4's record 1 (`spa2are1` destroyed) succeeded.
    station_destroyed: Option<i32>,
    /// The fighters' handles and the player's.
    handles: [Option<u32>; 2],
    /// The blows each fighter took while in collision with the other.
    rammed: [usize; 2],
}

/// One flight's trace, printed with `--nocapture`, its formation slots
/// turned in `frame` and its actor pairs tested in `pair`.
fn trace(
    bytes: &[u8],
    gravity: ActorGravity,
    repairs: Spa2Repairs,
    gate: ManoeuvreGate,
    frame: FormationFrame,
    pair: PairFrame,
    ticks: i32,
) -> Seen {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, "spa2scn1");
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    groups.formation_frame = frame;
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .expect("spa2scn1 assembles");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.path_fly_on = Some(VIEW_FAR);
    runtime.actor_gravity = gravity;
    runtime.spa2_repairs = repairs;
    runtime.manoeuvre_gate = gate;
    runtime.pair_frame = pair;
    let statics: BTreeMap<u16, String> = report
        .statics
        .iter()
        .map(|s| (s.handle.0, format!("{} #{}", s.resource, s.placement_key)))
        .collect();
    for (slot, label) in report.actor_labels.iter().enumerate() {
        println!("actor {slot}: {label} {:?}", report.actor_chassis.get(slot));
    }
    let handles: Vec<Option<TargetHandle>> = FIGHTERS
        .iter()
        .map(|&slot| runtime.actor_handles[runtime.ai[slot].actor_index])
        .collect();
    println!(
        "fighters' handles {handles:?}; the player's source {}",
        runtime.player_shot_source()
    );
    let input = MechInput::default();
    let start = runtime.tick;
    let mut last: [Last; 2] = [(-99, -99, None, -1, 0.0); 2];
    let mut statuses: Vec<Vec<Status>> = runtime
        .mission
        .objectives
        .iter()
        .map(|g| g.iter().map(|o| o.status).collect())
        .collect();
    let mut died: [Option<i32>; 2] = [None; 2];
    let mut seen = Seen {
        handles: [0, 1].map(|n| handles[n].map(|h| u32::from(h.0))),
        ..Seen::default()
    };
    let mut blows: [Vec<(i32, f32, Option<u32>)>; 2] = [Vec::new(), Vec::new()];
    while runtime.tick - start < ticks {
        runtime.step(&input);
        let tick = runtime.tick - start;
        for (n, &slot) in FIGHTERS.iter().enumerate() {
            let actor = &runtime.ai[slot];
            let target = actor.manoeuvre.target;
            let state = actor.rules.state;
            let man = actor.manoeuvre.current;
            let collided = actor.collision.consecutive;
            let now = durability(&runtime, slot);
            let at = actor.mech.position;
            let distance = target
                .and_then(|t| runtime.world.position(t))
                .map(|p| ((p.x - at.x).powi(2) + (p.z - at.z).powi(2)).sqrt());
            if (state, man, target) != (last[n].0, last[n].1, last[n].2)
                || (collided > 0) != (last[n].3 > 0)
                || tick % 1_800 == 0
            {
                println!(
                    "tick {tick:>6} fighter {n} (slot {slot}) state {state} manoeuvre {man} \
                     (prev {}, deadline {}, request {}, reverse {}) target {} at {:?} plan \
                     distance {:?} pos ({:.0}, {:.0}, {:.0}) heading {:.1} collided {collided} \
                     partner {:?} durability {now:.1} working 0x{:04x} persistent 0x{:04x}",
                    actor.manoeuvre.previous,
                    actor.manoeuvre.deadline_tick - runtime.tick,
                    actor.manoeuvre.request,
                    actor.manoeuvre.reverse_direction,
                    name(target, &statics),
                    target
                        .and_then(|t| runtime.world.position(t))
                        .map(|p| (p.x as i32, p.y as i32, p.z as i32)),
                    distance.map(|d| d as i32),
                    at.x,
                    at.y,
                    at.z,
                    actor.mech.heading_degrees,
                    actor.collision.partner,
                    actor.rules.targets.working,
                    actor.rules.targets.persistent,
                );
            }
            if now < last[n].4 - 0.001 && tick > 1 {
                blows[n].push((tick, last[n].4 - now, actor.mech.last_damaged_by));
                if collided > 0
                    && actor.collision.partner == Some(runtime.ai[FIGHTERS[1 - n]].actor_index)
                {
                    seen.rammed[n] += 1;
                }
                if blows[n].len() <= 40 || actor.mech.destroyed {
                    println!(
                        "tick {tick:>6} fighter {n} lost {:.2} (now {now:.1}), last damaged by {:?}, pos ({:.0}, {:.0}, {:.0}), other fighter at {:.0}",
                        last[n].4 - now,
                        actor.mech.last_damaged_by,
                        at.x,
                        at.y,
                        at.z,
                        {
                            let other = &runtime.ai[FIGHTERS[1 - n]].mech.position;
                            ((other.x - at.x).powi(2)
                                + (other.y - at.y).powi(2)
                                + (other.z - at.z).powi(2))
                            .sqrt()
                        }
                    );
                }
            }
            if man >= 0 && !actor.mech.destroyed {
                seen.manoeuvres[n].insert(man);
            }
            if actor.mech.destroyed && died[n].is_none() {
                died[n] = Some(tick);
                let killer = handles[n].and_then(|h| runtime.killer_of(h));
                seen.killer[n] = killer;
                println!(
                    "tick {tick:>6} fighter {n} DESTROYED, killer_of {killer:?} (fighters {handles:?}, player {}), last damaged by {:?}",
                    runtime.player_shot_source(),
                    actor.mech.last_damaged_by
                );
            }
            last[n] = (state, man, target, collided, now);
        }
        for (g, group) in runtime.mission.objectives.iter().enumerate() {
            for (r, objective) in group.iter().enumerate() {
                if statuses[g][r] != objective.status {
                    if objective.status == Status::Succeeded && r == 1 {
                        if g == 0 {
                            seen.defended = Some(tick);
                        } else if g == 4 {
                            seen.station_destroyed = Some(tick);
                        }
                    }
                    println!(
                        "tick {tick:>6} group {g} record {r}: {:?} -> {:?}",
                        statuses[g][r], objective.status
                    );
                    statuses[g][r] = objective.status;
                }
            }
        }
    }
    for (n, list) in blows.iter().enumerate() {
        let mut by: BTreeMap<String, (usize, f32)> = BTreeMap::new();
        for (_, amount, who) in list {
            let entry = by.entry(format!("{who:?}")).or_default();
            entry.0 += 1;
            entry.1 += amount;
        }
        println!("fighter {n}: {} blows, by last damager {by:?}", list.len());
    }
    seen.died = died;
    println!("{gravity:?} {repairs:?} {gate:?} {frame:?} {pair:?}: {seen:?}");
    seen
}

/// **The fighters draw from the aircraft table at the station, and live**:
/// with the player at his spawn, under the recovered gate they run only
/// the aircraft table's manoeuvres (2, 3, 7, 13), destroy the station's
/// `spa2are1` (their group's record 1) and are alive at tick 60,000, so the
/// player's "Defend Command Center" has not succeeded. Under the gate
/// before (every class), the control: they take manoeuvre 0 and its
/// unstick, 10, run into each other again and again and never destroy the
/// station.
///
/// **The control tests its pairs as before `RULE` 80**
/// (`PairFrame::Vehicles`, pinned 2026-11-14). `RULE` 80 (`d3150765`, the
/// owner's "Classic too": both builds' pair test at the two origins) lets
/// the same rams kill: under it, at the corrected starts, the gate before
/// has the fighters ram each other 25 times each and die at ticks 39,810
/// and 40,070, the first to a single blow of 148 points, so the control
/// counted 25 rams against the recovered gate's 9, short of four times.
/// Under the pair test before it they ram each other 86 times each and
/// live, which is the case the control is for: the gate before puts them
/// into each other again and again. The recovered gate flies `RULE` 80, as
/// every flight does.
///
/// **At the formation's starts before `RULE` 64** (R14's misread, the slots
/// unconverted, which G11 and D8 measured on), the second fighter starts on
/// the first one's other side, facing about, and under the gate before the
/// two ram each other to death by tick 45,000: kept as the deaths' case,
/// each credited to a fighter (the first to the other; the second, since
/// D8, possibly to itself through the first one's wreck), and the command
/// centre defended without the player. At the corrected starts the same
/// rams take a few points at a time and kill neither in 150,000 ticks.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn spa2_s_fighters_attack_the_station_as_aircraft_and_live() {
    let bytes = archive();
    let recovered = trace(
        &bytes,
        ActorGravity::Map,
        Spa2Repairs::Corrected,
        ManoeuvreGate::Mechs,
        FormationFrame::Scene,
        PairFrame::Origins,
        60_000,
    );
    for n in 0..2 {
        assert!(
            recovered.manoeuvres[n]
                .iter()
                .all(|m| [2, 3, 7, 13].contains(m)),
            "fighter {n} runs the aircraft table: {:?}",
            recovered.manoeuvres[n]
        );
        assert!(!recovered.manoeuvres[n].is_empty(), "fighter {n} attacks");
        assert_eq!(recovered.died[n], None, "fighter {n} lives");
    }
    assert!(
        recovered.station_destroyed.is_some(),
        "they destroy their target"
    );
    assert_eq!(recovered.defended, None, "not defended without the player");

    let before = trace(
        &bytes,
        ActorGravity::Map,
        Spa2Repairs::Corrected,
        ManoeuvreGate::Every,
        FormationFrame::Scene,
        PairFrame::Vehicles,
        50_000,
    );
    for n in 0..2 {
        assert!(
            before.manoeuvres[n].contains(&0) && before.manoeuvres[n].contains(&10),
            "before, fighter {n} in manoeuvre 0 and the unstick: {:?}",
            before.manoeuvres[n]
        );
        assert!(
            before.rammed[n] > 4 * recovered.rammed[n].max(1),
            "before, fighter {n} runs into the other: {} blows in collision with it, {} under the gate",
            before.rammed[n],
            recovered.rammed[n]
        );
    }
    assert_eq!(
        before.station_destroyed, None,
        "before, they never destroy their target"
    );

    // The deaths' case, at the misread starts.
    let before = trace(
        &bytes,
        ActorGravity::Map,
        Spa2Repairs::Corrected,
        ManoeuvreGate::Every,
        FormationFrame::Unconverted,
        PairFrame::Origins,
        50_000,
    );
    for n in 0..2 {
        assert!(
            before.manoeuvres[n].contains(&0) && before.manoeuvres[n].contains(&10),
            "before, misread, fighter {n} in manoeuvre 0 and the unstick: {:?}",
            before.manoeuvres[n]
        );
        assert!(
            before.died[n].is_some(),
            "before, misread, fighter {n} dies"
        );
    }
    // The first to die is rammed to death, credited to the other. The second
    // dies in the first one's wreck's blast or a later ram: since D8 a
    // wreck's blast is credited to the wreck's killer, both builds' rule, so
    // that death can be credited to the survivor itself (D8's census found
    // the same on spa2). Either way both are a fighter's.
    let first = if before.died[0] <= before.died[1] {
        0
    } else {
        1
    };
    assert_eq!(
        before.killer[first],
        Some(before.handles[1 - first]),
        "before, the first fighter to die is credited to the other"
    );
    assert!(
        before
            .handles
            .iter()
            .any(|h| before.killer[1 - first] == Some(*h)),
        "before, the second fighter's death is credited to a fighter: {:?}",
        before.killer[1 - first]
    );
    assert!(
        before.defended.is_some(),
        "before, defended with the player idle"
    );
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn spa2_s_fighters_at_the_station_diagnostic() {
    let bytes = archive();
    let ticks = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(60_000);
    let gravity = if std::env::var("MERCS_ACTOR_GRAVITY").is_ok_and(|v| v == "standard") {
        ActorGravity::Standard
    } else {
        ActorGravity::Map
    };
    let gate = if std::env::var("MERCS_MANOEUVRE_GATE").is_ok_and(|v| v == "every") {
        ManoeuvreGate::Every
    } else {
        ManoeuvreGate::Mechs
    };
    let frame = if std::env::var("MERCS_FORMATION_FRAME").is_ok_and(|v| v == "before") {
        FormationFrame::Unconverted
    } else {
        FormationFrame::Scene
    };
    let pair = if std::env::var("MERCS_PAIR_FRAME").is_ok_and(|v| v == "vehicles") {
        PairFrame::Vehicles
    } else {
        PairFrame::Origins
    };
    trace(
        &bytes,
        gravity,
        Spa2Repairs::Corrected,
        gate,
        frame,
        pair,
        ticks,
    );
}
