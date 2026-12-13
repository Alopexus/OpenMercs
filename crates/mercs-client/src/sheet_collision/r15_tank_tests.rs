// R15's follow-up: bet2's friendly tank against a player who comes for it
// (the owner, 2026-10-24: "I'd say we'll iterate on bet2's tank until it
// survives long enough to meet up with the player for help. It's marked as a
// secondary objective so lets ensure that it's possible to complete it.").
// A measurement, printed: no window, the client's own mission build.
//
// MERCS_R15_PLAYER chooses the player:
// - `asflown`: his recorded flight (MERCS_R15_FLIGHT) replayed with his
//   inputs, as `--replay-check` does, the trial rules laid over it (the
//   replay parts from its checkpoints where they change his fight);
// - `seek`: a scripted pilot who heads for the tank from the start at
//   MERCS_R15_THROTTLE (default 1), turns on any LBT within
//   MERCS_R15_ENGAGE metres (default 450) and fires an alpha strike every
//   MERCS_R15_VOLLEY seconds (default 4) while it is within 4 degrees;
// - `ignore`: a pilot who leaves it: straight to the player's nav points
//   (Nav Alpha, marker 6, then Nav Beta, marker 1), firing at nothing;
// - `idle`: the player stands at the start;
// - `win` (R15t): a scripted pilot who fights the car's attacker (group 1)
//   first, then the LBTs, then group 3, as `seek` fights.
// MERCS_R15_PRESET=classic|enhanced (default enhanced) the preset for the
// scripted pilots (his recording keeps its own ruleset); MERCS_R15_FACTOR
// the tank's armour over its chassis' own (default 1: the trial owns it,
// the ruleset's tank armour pinned authored); MERCS_R15_DRIVE=held|ordered
// (default ordered); MERCS_R15_TICKS the run (default 240 s).
use super::*;
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::mission::Status;

/// bet2scn1's friendly tank, the hostile LBTs and their groups.
const TANK_GROUP: u8 = 4;
const LBT_GROUP: u8 = 2;
const TICKS_PER_SECOND: i32 = 181;

fn status_letter(status: Status) -> char {
    match status {
        Status::Pending => '.',
        Status::Active => 'a',
        Status::Succeeded => 'S',
        Status::Failed => 'F',
        Status::TimedOut => 'T',
    }
}

/// Plan distance in metres between two runtime points (centimetres).
fn metres(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1) / 100.0
}

/// The signed angle in degrees from `heading` to the bearing of `to` from
/// `from`, in (-180, 180]; forward is `(sin h, cos h)` in (x, z).
fn bearing_error(from: (f32, f32), heading: f32, to: (f32, f32)) -> f32 {
    let bearing = (to.0 - from.0).atan2(to.1 - from.1).to_degrees();
    let mut e = bearing - heading;
    while e > 180.0 {
        e -= 360.0;
    }
    while e <= -180.0 {
        e += 360.0;
    }
    e
}

fn plan(p: mercs_sim::movement::Vector3) -> (f32, f32) {
    (p.x, p.z)
}

fn armour_of(mech: &mercs_sim::mech::MechState) -> f32 {
    mech.sections
        .iter()
        .map(|s| s.front_armor + s.rear_armor)
        .sum()
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "R15 measurement; set MERCS_PRJ (and MERCS_R15_FLIGHT for asflown); run alone"]
fn r15_bet2_s_tank_against_a_player() {
    let var = |name: &str| std::env::var(name).ok();
    let mode = var("MERCS_R15_PLAYER").unwrap_or_else(|| "seek".into());
    let factor: f32 = var("MERCS_R15_FACTOR")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let ordered = var("MERCS_R15_DRIVE").is_none_or(|v| v != "held");
    let classic = var("MERCS_R15_PRESET").is_some_and(|v| v == "classic");
    let throttle: f32 = var("MERCS_R15_THROTTLE")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let engage: f32 = var("MERCS_R15_ENGAGE")
        .and_then(|v| v.parse().ok())
        .unwrap_or(450.0);
    let volley: f32 = var("MERCS_R15_VOLLEY")
        .and_then(|v| v.parse().ok())
        .unwrap_or(4.0);
    let end = var("MERCS_R15_TICKS")
        .and_then(|v| v.parse().ok())
        .unwrap_or(240 * TICKS_PER_SECOND);
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let sound = crate::audio::SoundHost::null(&bytes);
    use mercs_campaign::ruleset::{Ruleset, TankArmour, TankDrive};
    let drive = if ordered {
        TankDrive::Ordered
    } else {
        TankDrive::Held
    };
    let mut client = if mode == "asflown" {
        let file = var("MERCS_R15_FLIGHT").expect("MERCS_R15_FLIGHT names his recording");
        let flight = crate::flight_record::Flight::load(std::path::Path::new(&file))
            .expect("the flight loads");
        crate::replay_mission(&bytes, &path, flight, sound)
            .expect("the replay builds")
            .client
    } else {
        let mut ruleset = if classic {
            Ruleset::CLASSIC
        } else {
            Ruleset::ENHANCED
        };
        ruleset.rules.tank_armour = TankArmour::AsAuthored;
        ruleset.rules.tank_drive = drive;
        crate::campaign::pin_ruleset(Some(ruleset));
        let arguments = ["bet2scn1", "--mech", "catapult"].map(String::from);
        let built = crate::build_mission(
            &bytes,
            &path,
            &arguments,
            Some("catapult".into()),
            None,
            sound,
        );
        crate::campaign::pin_ruleset(None);
        built.expect("bet2scn1 builds").client
    };
    let runtime = &mut client.runtime;
    // The trial: the drive as asked, the armour authored times the factor.
    // MERCS_R15_DRIVE=fighting: on its way, its turret on its last attacker
    // (R15s); MERCS_R15_DRIVE=armed: and its bins filled back as it goes
    // (R15u). MERCS_R15_ARMOUR=rear:<k>: every rear armour set to its
    // front's, then both k times, through the rule's own apply.
    let sim_drive = match var("MERCS_R15_DRIVE").as_deref() {
        Some("held") => mercs_sim::bet2_tank::TankDrive::Held,
        Some("fighting") => mercs_sim::bet2_tank::TankDrive::Fighting,
        Some("armed") => mercs_sim::bet2_tank::TankDrive::Armed,
        Some("split") => mercs_sim::bet2_tank::TankDrive::Split,
        Some(v) if v.starts_with("armed:") => mercs_sim::bet2_tank::TankDrive::Rationed(
            v[6..]
                .parse::<f32>()
                .map_or(2, |f| (f * 4.0).round().clamp(1.0, 3.0) as u8),
        ),
        _ => mercs_sim::bet2_tank::TankDrive::Ordered,
    };
    let sim_armour = var("MERCS_R15_ARMOUR")
        .and_then(|v| {
            v.strip_prefix("rear:")
                .and_then(|k| k.parse::<f32>().ok())
                .map(|x| (x * 4.0).round().clamp(1.0, 508.0) as u16)
        })
        .map_or(
            mercs_sim::bet2_tank::TankArmour::AsAuthored,
            mercs_sim::bet2_tank::TankArmour::RearAsFront,
        );
    let _ = mercs_sim::bet2_tank::apply(runtime, "bet2scn1", sim_armour, sim_drive);
    println!("R15f trial: sim drive {sim_drive:?}, armour {sim_armour:?}");
    // MERCS_R15_SPLIT=<rounds>: its fight turns on a second LBT when its
    // rounds are down to that many (the owner's split at any mark; the
    // drive `split` turns at half).
    if let Some(rounds) = var("MERCS_R15_SPLIT").and_then(|v| v.parse::<i32>().ok()) {
        runtime.tank_split_at = Some((TANK_GROUP, rounds));
    }
    println!("R15f trial: split {:?}", runtime.tank_split_at);
    // R15t: MERCS_R15_LBT=never|authored lays bet2's LBTs' flee rule over
    // the build's (unset, the ruleset's or the recording's stands).
    let lbt_flee = match var("MERCS_R15_LBT").as_deref() {
        Some("never") => Some(mercs_sim::bet2_lbts::LbtFlee::Never),
        Some("authored") => Some(mercs_sim::bet2_lbts::LbtFlee::Authored),
        _ => None,
    };
    if let Some(flee) = lbt_flee {
        let _ = mercs_sim::bet2_lbts::apply(runtime, "bet2scn1", flee);
    }
    println!(
        "R15f trial: lbt flee {lbt_flee:?}, the group that never flees {:?}",
        runtime.lbt_stay.group
    );
    let tank = runtime
        .ai
        .iter()
        .position(|a| a.group == TANK_GROUP && a.mech.spec.actor_class == 4)
        .expect("bet2's friendly tank");
    let authored = armour_of(&runtime.ai[tank].mech);
    if (factor - 1.0).abs() > f32::EPSILON {
        mercs_sim::difficulty::scale_armour(&mut runtime.ai[tank].mech, factor);
    }
    // MERCS_R15_INTERNAL=<k>: its internal structure times k too (a trial;
    // the armour rule never touches it).
    if let Some(k) = var("MERCS_R15_INTERNAL").and_then(|v| v.parse::<f32>().ok()) {
        let mech = &mut runtime.ai[tank].mech;
        let built = mech.spec.sections.iter_mut();
        let live = mech.sections.iter_mut();
        let undamaged = mech.undamaged.iter_mut();
        for section in built.chain(live).chain(undamaged) {
            section.internal *= k;
        }
        println!("R15f trial: the tank's internal structure x{k}");
    }
    // MERCS_R15_LEAVE=<s>: its first record (the fight, 30 s) ends at s, so
    // its go-direct to marker 9 comes then (a trial).
    if let Some(s) = var("MERCS_R15_LEAVE").and_then(|v| v.parse::<i32>().ok()) {
        let star = runtime
            .mission
            .spec
            .stars
            .iter()
            .position(|st| st.group_index == i32::from(TANK_GROUP))
            .expect("the tank's group");
        runtime.mission.spec.stars[star].objectives[1].deadline_seconds = s;
        println!("R15f trial: the tank's fight record ends at {s} s");
    }
    // MERCS_R15_SPEED=<k>: its movement capacity times k (a trial).
    if let Some(k) = var("MERCS_R15_SPEED").and_then(|v| v.parse::<f32>().ok()) {
        let m = &mut runtime.ai[tank].mech.spec.movement;
        *m = (*m as f32 * k).round() as i32;
        println!("R15f trial: the tank's top speed x{k}");
    }
    // R15u: MERCS_R15_AMMO=<k>: every bin of the tank's that holds rounds
    // times k (a trial).
    if let Some(k) = var("MERCS_R15_AMMO").and_then(|v| v.parse::<i32>().ok()) {
        for bin in &mut runtime.ai[tank].mech.ammunition {
            if bin.rounds > 0 && bin.rounds != mercs_sim::ammunition::UNLIMITED {
                bin.rounds *= k;
            }
        }
        println!("R15u trial: the tank's rounds x{k}");
    }
    println!(
        "R15u the tank's bins (class, rounds): {:?}",
        runtime.ai[tank]
            .mech
            .ammunition
            .iter()
            .map(|b| (b.class_index, b.rounds))
            .collect::<Vec<_>>()
    );
    let lbts: Vec<usize> = (0..runtime.ai.len())
        .filter(|i| runtime.ai[*i].group == LBT_GROUP)
        .collect();
    println!(
        "R15f bet2scn1: player {mode}, preset {}, drive {drive:?}, armour x{factor} ({authored:.0} -> {:.0}), throttle {throttle}, engage {engage} m, volley {volley} s, tank AI {tank}, LBTs {lbts:?}, player group {}",
        if mode == "asflown" {
            "as recorded"
        } else if classic {
            "classic"
        } else {
            "enhanced"
        },
        armour_of(&runtime.ai[tank].mech),
        runtime.pilots[0].group
    );
    // The player's group's records, as the evaluator reads them.
    let player_star = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == i32::from(runtime.pilots[0].group))
        .unwrap_or(0);
    for (record, o) in runtime.mission.spec.stars[player_star]
        .objectives
        .iter()
        .enumerate()
    {
        let bound: Vec<String> = runtime
            .bound
            .get(player_star)
            .and_then(|s| s.get(record))
            .map(|b| {
                b.handles()
                    .iter()
                    .map(|h| format!("{:#06x}", h.0))
                    .collect()
            })
            .unwrap_or_default();
        println!(
            "#spec record {record} kind {:#x} {:?} visible {} deadline {} deps {:?} {:?} control {:?} bound {bound:?}",
            o.kind_mask,
            o.requirement,
            o.visible,
            o.deadline_seconds,
            o.dependency_mode,
            o.dependencies
                .iter()
                .map(|d| format!(
                    "{:?} {}.{}",
                    d.relation, d.reference.group, d.reference.record
                ))
                .collect::<Vec<_>>(),
            o.control_target
                .map(|r| format!("{}.{}", r.group, r.record)),
        );
    }
    // R15t: MERCS_R15_TRACE=1 prints every group's records, every AI actor,
    // and then each actor's state changes (with its weapons), each death
    // (with who last damaged it) and each record's change, all groups.
    let trace = var("MERCS_R15_TRACE").is_some_and(|v| v == "1");
    if trace {
        r15t_trace_header(runtime);
    }
    let mut trace_state: Vec<i16> = vec![i16::MIN; runtime.ai.len()];
    let mut trace_dead: Vec<bool> = vec![false; runtime.ai.len()];
    let mut trace_records: Vec<Vec<Status>> = runtime
        .mission
        .objectives
        .iter()
        .map(|s| s.iter().map(|o| o.status).collect())
        .collect();
    let markers: Vec<(f32, f32)> = [6, 1]
        .iter()
        .filter_map(|m| runtime.world.markers.get(*m).map(|k| plan(k.position)))
        .collect();
    // The turn's sign: the first second turns the legs at rest, and reads
    // which way the heading went.
    let calibrate = TICKS_PER_SECOND;
    let mut sign = 1.0_f32;
    let muzzle = runtime.stand_ins().muzzle_height;
    let ripple: i32 = if var("MERCS_R15_FIRE").is_some_and(|v| v == "alpha") {
        0
    } else {
        var("MERCS_R15_RIPPLE")
            .and_then(|v| v.parse().ok())
            .unwrap_or(20)
    };
    let tilt_sign: f32 = var("MERCS_R15_TILT_SIGN")
        .and_then(|v| v.parse().ok())
        .unwrap_or(-1.0);
    let start_heading = client.runtime.pilots[0].mech.heading_degrees;
    let mut route = 0usize;
    let mut shots_by_state: std::collections::BTreeMap<i16, (u32, u32)> = Default::default();
    let mut met = false;
    let mut last_volley = i32::MIN / 2;
    let mut last = plan(client.runtime.pilots[0].mech.position);
    let mut died: Option<i32> = None;
    let mut first_within: [Option<i32>; 3] = [None; 3];
    let mut closest = (f32::MAX, 0);
    let mut lbt_died: Vec<Option<i32>> = vec![None; lbts.len()];
    let mut lbt_state: Vec<i16> = vec![i16::MIN; lbts.len()];
    let mut record_done: std::collections::BTreeMap<usize, (i32, Status)> = Default::default();
    let mut volleys = 0u32;
    // R15u: the turret on its way, per tick in go-direct (state 8): ticks,
    // ticks with a turret target, ticks the trigger is pulled, the fire
    // decisions taken (the scheduled tick moved), and of those the ones
    // aimed within the window by the torso; the first few decisions printed.
    let mut way = [0u32; 5];
    let mut way_due: Option<i32> = None;
    let mut way_printed = 0u32;
    let refill = var("MERCS_R15_REFILL")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|f| *f > 0.0);
    let mut travelled = 0.0_f32;
    println!(
        "s\tpx\tpz\tp_mps\tp_heat\tp_armour\tp_dead\ttx\ttz\tt_state\tt_armour\tt_dead\tdist\tlbts_alive\tlbt_dists\trecords\tend"
    );
    while client.runtime.tick < end {
        let rt = &client.runtime;
        let tick = rt.tick;
        let me = plan(rt.pilots[0].mech.position);
        let heading = rt.pilots[0].mech.heading_degrees;
        let mut actions = ActionState::default();
        if mode != "asflown" && mode != "idle" {
            if tick < calibrate {
                actions.turn = 1.0;
            } else {
                if tick == calibrate {
                    let turned = heading - start_heading;
                    sign = if turned.rem_euclid(360.0) < 180.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    println!("#calibrate turn +1 moved the heading {turned:.1} deg: sign {sign}");
                }
                let live_lbts: Vec<usize> = lbts
                    .iter()
                    .copied()
                    .filter(|i| !rt.ai[*i].mech.destroyed)
                    .collect();
                let nearest = live_lbts
                    .iter()
                    .map(|i| (*i, metres(me, plan(rt.ai[*i].mech.position))))
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                // Once it has met the tank (within 150 m) it hunts the LBTs
                // left, wherever they are.
                if !rt.ai[tank].mech.destroyed
                    && metres(me, plan(rt.ai[tank].mech.position)) <= 150.0
                {
                    met = true;
                }
                // R15t's `win`: the car's attacker first (group 1), then the
                // LBTs, nearest first, then group 3, each fought within the
                // engage range and walked to beyond it.
                let win_target = (mode == "win")
                    .then(|| {
                        [1u8, LBT_GROUP, 3].iter().find_map(|g| {
                            (0..rt.ai.len())
                                .filter(|i| rt.ai[*i].group == *g && !rt.ai[*i].mech.destroyed)
                                .map(|i| (i, metres(me, plan(rt.ai[i].mech.position))))
                                .min_by(|a, b| a.1.total_cmp(&b.1))
                        })
                    })
                    .flatten();
                let nearest = if mode == "win" { win_target } else { nearest };
                let (goal, firing) = if mode == "win" {
                    match win_target {
                        Some((i, d)) => (plan(rt.ai[i].mech.position), d <= engage),
                        None => (me, false),
                    }
                } else if mode == "seek" {
                    match nearest {
                        Some((i, d)) if d <= engage => (plan(rt.ai[i].mech.position), true),
                        _ if !met && !rt.ai[tank].mech.destroyed => {
                            (plan(rt.ai[tank].mech.position), false)
                        }
                        Some((i, _)) => (plan(rt.ai[i].mech.position), false),
                        None => (me, false),
                    }
                } else {
                    // ignore: the nav points in turn.
                    if route < markers.len() && metres(me, markers[route]) < 60.0 {
                        route += 1;
                    }
                    (markers.get(route).copied().unwrap_or(me), false)
                };
                let error = bearing_error(me, heading, goal);
                actions.turn = (sign * error / 15.0).clamp(-1.0, 1.0);
                let close = metres(me, goal);
                // The torso pitched at the target when firing: the drop
                // from the muzzle height to its middle over the range, in
                // the controller's tilt units (90 degrees full scale),
                // MERCS_R15_TILT_SIGN the direction that is down.
                if firing {
                    let target_y = nearest.map_or(0.0, |(i, _)| rt.ai[i].mech.position.y);
                    let drop_m = (rt.pilots[0].mech.position.y + muzzle - target_y) / 100.0 - 1.5;
                    let pitch = drop_m.atan2(close.max(1.0)).to_degrees();
                    actions.torso_tilt = tilt_sign * pitch / 90.0;
                }
                actions.throttle = if (mode == "seek" || mode == "win") && firing && close < 120.0 {
                    0.0
                } else if error.abs() > 60.0 {
                    throttle.min(0.3)
                } else {
                    throttle
                };
                // MERCS_R15_FIRE=alpha: an alpha strike every `volley`
                // seconds; otherwise (ripple) group 0's key pressed every
                // MERCS_R15_RIPPLE ticks (default 20), one weapon a press.
                if firing && error.abs() < 4.0 {
                    if ripple == 0 {
                        if tick - last_volley >= (volley * TICKS_PER_SECOND as f32) as i32 {
                            actions.fire_all = true;
                            last_volley = tick;
                            volleys += 1;
                        }
                    } else if tick % ripple < ripple / 2 {
                        actions.fire_group = Some(0);
                        if tick % ripple == 0 {
                            volleys += 1;
                        }
                    }
                }
            }
        }
        let state_before = client.runtime.ai[tank].rules.state;
        client.step(&actions);
        // R15u: MERCS_R15_REFILL=<fraction>: as it enters go-direct, its bins
        // back to that fraction of the rounds it was built with (1 all of
        // them; a trial, a tick late).
        if let Some(fraction) = refill
            && state_before != 8
            && client.runtime.ai[tank].rules.state == 8
        {
            let mech = &mut client.runtime.ai[tank].mech;
            for bin in &mut mech.ammunition {
                if let Some(built) = mech
                    .spec
                    .ammunition
                    .iter()
                    .find(|b| b.class_index == bin.class_index)
                {
                    if built.rounds > 0 {
                        bin.rounds = bin
                            .rounds
                            .max((built.rounds as f32 * fraction).round() as i32);
                    }
                }
            }
            println!(
                "R15u trial: the tank's bins refilled to x{fraction} at tick {}",
                client.runtime.tick
            );
        }
        let rt = &client.runtime;
        let tick = rt.tick;
        let me = plan(rt.pilots[0].mech.position);
        travelled += metres(me, last);
        let t = &rt.ai[tank];
        let sections = || {
            t.mech
                .sections
                .iter()
                .map(|s| format!("{:.0}/{:.0}/{:.0}", s.front_armor, s.rear_armor, s.internal))
                .collect::<Vec<_>>()
                .join(" ")
        };
        if t.mech.destroyed && died.is_none() {
            died = Some(tick);
            println!(
                "#tank destroyed at tick {tick} ({:.1} s): sections front/rear/internal {}",
                tick as f32 / 181.0,
                sections()
            );
        }
        // Its shots: a weapon whose recycle began this tick fired.
        let fired = t
            .mech
            .slots
            .iter()
            .filter(|s| s.recycle_started == tick)
            .count() as u32;
        if !t.mech.destroyed {
            let state = t.rules.state;
            let e = shots_by_state.entry(state).or_insert((0u32, 0u32));
            e.0 += fired;
            e.1 += 1;
            // Each shot's target and what its bins hold after it.
            if fired > 0 {
                let rounds = t
                    .mech
                    .ammunition
                    .iter()
                    .map(|b| b.rounds.to_string())
                    .collect::<Vec<_>>()
                    .join("/");
                let slots = t
                    .mech
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.recycle_started == tick)
                    .map(|(i, _)| i.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                println!(
                    "#shot tick {tick} ({:.1} s): state {state} working {:#06x} slots [{slots}] rounds left {rounds}",
                    tick as f32 / 181.0,
                    t.rules.targets.working
                );
            }
        }
        if !t.mech.destroyed && t.rules.state == 8 {
            way[0] += 1;
            let turret = rt.tank_turret_target.filter(|(at, _)| *at == tank);
            way[1] += u32::from(turret.is_some());
            way[2] += u32::from(t.input.fire);
            let due = t.next_fire_decision_tick;
            if due != way_due {
                way[3] += 1;
                let aim = turret.and_then(|(_, h)| {
                    rt.world.position(mercs_sim::ai::TargetHandle(h)).map(|p| {
                        let at = plan(t.mech.position);
                        (
                            bearing_error(at, t.mech.torso_heading_degrees(), plan(p)),
                            metres(at, plan(p)),
                        )
                    })
                });
                let aimed = aim.is_some_and(|(e, _)| e.abs() <= 10.0);
                way[4] += u32::from(aimed);
                if way_printed < 40 {
                    way_printed += 1;
                    println!(
                        "#way tick {tick} ({:.1} s): decision due {:?} -> {:?}, turret {:?}, torso off by {:?} deg at {:?} m, pan {:.1} asked {:.1}, fire {}",
                        tick as f32 / 181.0,
                        way_due,
                        due,
                        turret.map(|(_, h)| format!("{h:#06x}")),
                        aim.map(|(e, _)| (e * 10.0).round() / 10.0),
                        aim.map(|(_, d)| d.round()),
                        t.mech.torso_pan_ramp.current,
                        t.input.torso_pan,
                        t.input.fire
                    );
                }
                way_due = due;
            }
        }
        if tick % TICKS_PER_SECOND == 0 && !t.mech.destroyed {
            println!(
                "#tank {} s: {} | state {} working {:#06x} last attacker {:?} pan {:.1} (limit {:.1}, asked {:.1}) fire {}",
                tick / TICKS_PER_SECOND,
                sections(),
                t.rules.state,
                t.rules.targets.working,
                t.mech.last_damaged_by.map(|h| format!("{h:#06x}")),
                t.mech.torso_pan_ramp.current,
                t.mech.spec.torso_pan_limit_degrees,
                t.input.torso_pan,
                t.input.fire
            );
        }
        let d = metres(me, plan(t.mech.position));
        if died.is_none() {
            for (k, r) in [500.0, 300.0, 150.0].iter().enumerate() {
                if d <= *r {
                    first_within[k].get_or_insert(tick);
                }
            }
            if d < closest.0 {
                closest = (d, tick);
            }
        }
        for (k, i) in lbts.iter().enumerate() {
            if rt.ai[*i].mech.destroyed {
                lbt_died[k].get_or_insert(tick);
            }
            // Each LBT's state changes, with its armour and where the tank is.
            let a = &rt.ai[*i];
            if lbt_state[k] != a.rules.state {
                println!(
                    "#lbt {i} tick {tick} ({:.1} s): state {} -> {} working {:#06x} saved {:?} armour {:.0} of {:.0}, {:.0} m from the tank, order flags {:#06x}",
                    tick as f32 / 181.0,
                    lbt_state[k],
                    a.rules.state,
                    a.rules.targets.working,
                    a.rules.saved.peek(),
                    armour_of(&a.mech),
                    a.mech
                        .undamaged
                        .iter()
                        .map(|s| s.front_armor + s.rear_armor)
                        .sum::<f32>(),
                    metres(plan(a.mech.position), plan(t.mech.position)),
                    a.order_flags
                );
                lbt_state[k] = a.rules.state;
            }
        }
        if trace {
            r15t_trace_tick(
                rt,
                tank,
                &mut trace_state,
                &mut trace_dead,
                &mut trace_records,
            );
        }
        for (record, state) in rt.mission.objectives[player_star].iter().enumerate() {
            if state.status.is_terminal() {
                record_done.entry(record).or_insert((tick, state.status));
            }
        }
        if tick % TICKS_PER_SECOND == 0 {
            let records: String = rt.mission.objectives[player_star]
                .iter()
                .map(|o| status_letter(o.status))
                .collect();
            let lbt_d: Vec<String> = lbts
                .iter()
                .map(|i| {
                    let a = &rt.ai[*i];
                    if a.mech.destroyed {
                        "x".into()
                    } else {
                        format!(
                            "{:.0}/s{}/{:#06x}",
                            metres(plan(a.mech.position), plan(t.mech.position)),
                            a.rules.state,
                            a.rules.targets.working
                        )
                    }
                })
                .collect();
            println!(
                "{}\t{:.0}\t{:.0}\t{:.1}\t{:.0}\t{:.0}\t{}\t{:.0}\t{:.0}\t{}\t{:.0}\t{}\t{:.0}\t{}\t{}\t{records}\t{:?}",
                tick / TICKS_PER_SECOND,
                me.0 / 100.0,
                me.1 / 100.0,
                metres(me, last) * TICKS_PER_SECOND as f32,
                rt.pilots[0].mech.heat.current,
                armour_of(&rt.pilots[0].mech),
                rt.pilots[0].mech.destroyed,
                t.mech.position.x / 100.0,
                t.mech.position.z / 100.0,
                t.rules.state,
                armour_of(&t.mech),
                t.mech.destroyed,
                d,
                lbts.iter().filter(|i| !rt.ai[**i].mech.destroyed).count(),
                lbt_d.join(","),
                rt.mission_end.reason(),
            );
        }
        last = me;
    }
    let s = |t: Option<i32>| t.map_or("-".to_owned(), |t| format!("{:.1}", t as f32 / 181.0));
    println!(
        "R15f summary: player {mode}, preset {}, armour x{factor}, drive {drive:?}: tank destroyed {} s; within 500 m {} s, 300 m {} s, 150 m {} s; closest {:.0} m at {:.1} s; LBTs destroyed {:?} s; volleys {volleys}; player travelled {:.0} m",
        if mode == "asflown" {
            "as recorded"
        } else if classic {
            "classic"
        } else {
            "enhanced"
        },
        s(died),
        s(first_within[0]),
        s(first_within[1]),
        s(first_within[2]),
        closest.0,
        closest.1 as f32 / 181.0,
        lbt_died.iter().map(|t| s(*t)).collect::<Vec<_>>(),
        travelled
    );
    println!(
        "R15f tank shots by state (state: shots in seconds, per second): {:?}",
        shots_by_state
            .iter()
            .map(|(state, (shots, ticks))| {
                let s = *ticks as f32 / 181.0;
                format!(
                    "{state}: {shots} in {s:.1} s, {:.2}/s",
                    *shots as f32 / s.max(0.01)
                )
            })
            .collect::<Vec<_>>()
    );
    println!(
        "R15u turret on its way (state 8): {} ticks, {} with a turret target, {} with the trigger pulled, {} fire decisions, {} of them aimed within 10 degrees; bins filled as it left {}",
        way[0], way[1], way[2], way[3], way[4], client.runtime.tank_rearmed
    );
    println!(
        "R15f records ended: {:?}",
        record_done
            .iter()
            .map(|(r, (t, st))| format!("{r} {st:?} {:.1} s", *t as f32 / 181.0))
            .collect::<Vec<_>>()
    );
    println!(
        "R15f lbt stay: group {:?}, refused {} updates, actors (AI, first tick) {:?}; mission end {:?}",
        client.runtime.lbt_stay.group,
        client.runtime.lbt_stay.refused,
        client.runtime.lbt_stay.actors,
        client.runtime.mission_end.reason()
    );
}

/// R15t's trace header: every group's records (kind, requirement, deadline,
/// dependencies, control, bound handles) and every AI actor (group, handle,
/// class, skill, weapons, where).
fn r15t_trace_header(rt: &mercs_sim::mission_runtime::MissionRuntime) {
    for (star, spec) in rt.mission.spec.stars.iter().enumerate() {
        for (record, o) in spec.objectives.iter().enumerate() {
            let bound: Vec<String> = rt
                .bound
                .get(star)
                .and_then(|s| s.get(record))
                .map(|b| {
                    b.handles()
                        .iter()
                        .map(|h| format!("{:#06x}", h.0))
                        .collect()
                })
                .unwrap_or_default();
            println!(
                "#group {} record {record} kind {:#x} {:?} visible {} deadline {} mode {} limit {} deps {:?} {:?} control {:?} bound {bound:?}",
                spec.group_index,
                o.kind_mask,
                o.requirement,
                o.visible,
                o.deadline_seconds,
                o.assignment_mode,
                o.actor_limit,
                o.dependency_mode,
                o.dependencies
                    .iter()
                    .map(|d| format!(
                        "{:?} {}.{}",
                        d.relation, d.reference.group, d.reference.record
                    ))
                    .collect::<Vec<_>>(),
                o.control_target
                    .map(|r| format!("{}.{}", r.group, r.record)),
            );
        }
    }
    for (i, a) in rt.ai.iter().enumerate() {
        let handle = rt
            .actor_handles
            .get(a.actor_index)
            .copied()
            .flatten()
            .map(|h| format!("{:#06x}", h.0));
        println!(
            "#actor AI {i} group {} actor {} handle {handle:?} class {} skill {} weapons {} at ({:.0}, {:.0}) m armour {:.0}",
            a.group,
            a.actor_index,
            a.mech.spec.actor_class,
            a.config.skill,
            a.mech.slots.len(),
            a.mech.position.x / 100.0,
            a.mech.position.z / 100.0,
            armour_of(&a.mech)
        );
    }
    for i in r15t_bound_statics(rt) {
        if let Some(s) = rt.world.statics.get(i32::from(i)) {
            println!(
                "#static {:#06x} at ({:.0}, {:.0}) m, hit points {}, present {}",
                0x0400 | i,
                s.position.x / 100.0,
                s.position.z / 100.0,
                s.hit_points,
                s.present
            );
        }
    }
    for m in 0..rt.world.markers.len() {
        if let Some(k) = rt.world.markers.get(m as i32) {
            println!(
                "#marker {m} at ({:.0}, {:.0}) m, radius {:.0} m, in use {}",
                k.position.x / 100.0,
                k.position.z / 100.0,
                k.radius / 100.0,
                k.in_use
            );
        }
    }
    println!(
        "#player at ({:.0}, {:.0}) m, group {}",
        rt.pilots[0].mech.position.x / 100.0,
        rt.pilots[0].mech.position.z / 100.0,
        rt.pilots[0].group
    );
}

/// The static objects (handle family 4) any record binds, by index.
fn r15t_bound_statics(rt: &mercs_sim::mission_runtime::MissionRuntime) -> Vec<u16> {
    let mut statics: Vec<u16> = rt
        .bound
        .iter()
        .flatten()
        .flat_map(|b| b.handles().iter().map(|h| h.0))
        .filter(|h| h >> 8 == 4)
        .map(|h| h & 0xff)
        .collect();
    statics.sort_unstable();
    statics.dedup();
    statics
}

/// R15t's per-tick trace: each AI actor's state change (armour, weapons
/// that can fire of its weapons, out of ammunition, order flags, where, how
/// far from the player and the tank), each death (who last damaged it) and
/// each record's change, every group.
fn r15t_trace_tick(
    rt: &mercs_sim::mission_runtime::MissionRuntime,
    tank: usize,
    states: &mut [i16],
    dead: &mut [bool],
    records: &mut [Vec<Status>],
) {
    let tick = rt.tick;
    let me = plan(rt.pilots[0].mech.position);
    let t = plan(rt.ai[tank].mech.position);
    for (i, a) in rt.ai.iter().enumerate() {
        let at = plan(a.mech.position);
        if states[i] != a.rules.state && !a.mech.destroyed {
            let fireable = (0..a.mech.slots.len())
                .filter(|s| a.mech.can_fire(*s))
                .count();
            let destroyed = a.mech.slots.iter().filter(|s| s.destroyed).count();
            println!(
                "#state tick {tick} ({:.1} s) AI {i} group {}: {} -> {} working {:#06x} armour {:.0} weapons {fireable} of {} can fire ({destroyed} destroyed) out_of_ammo {} flags {:#06x} at ({:.0}, {:.0}) m, {:.0} m from the player, {:.0} m from the tank",
                tick as f32 / 181.0,
                a.group,
                states[i],
                a.rules.state,
                a.rules.targets.working,
                armour_of(&a.mech),
                a.mech.slots.len(),
                a.mech.is_out_of_ammunition(),
                a.order_flags,
                at.0 / 100.0,
                at.1 / 100.0,
                metres(at, me),
                metres(at, t)
            );
            states[i] = a.rules.state;
        }
        if a.mech.destroyed && !dead[i] {
            dead[i] = true;
            println!(
                "#death tick {tick} ({:.1} s) AI {i} group {} at ({:.0}, {:.0}) m, last damaged by {:?}, {:.0} m from the player",
                tick as f32 / 181.0,
                a.group,
                at.0 / 100.0,
                at.1 / 100.0,
                a.mech.last_damaged_by.map(|h| format!("{h:#06x}")),
                metres(at, me)
            );
        }
    }
    for (star, list) in rt.mission.objectives.iter().enumerate() {
        for (record, o) in list.iter().enumerate() {
            if records[star][record] != o.status {
                println!(
                    "#record tick {tick} ({:.1} s) group {} record {record}: {:?} -> {:?}; the player at ({:.0}, {:.0}) m",
                    tick as f32 / 181.0,
                    rt.mission.spec.stars[star].group_index,
                    records[star][record],
                    o.status,
                    me.0 / 100.0,
                    me.1 / 100.0
                );
                records[star][record] = o.status;
            }
        }
    }
    if tick % (5 * TICKS_PER_SECOND) == 0 {
        let row: Vec<String> = rt
            .ai
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let at = plan(a.mech.position);
                format!(
                    "{i}:g{}s{}{}({:.0},{:.0})",
                    a.group,
                    a.rules.state,
                    if a.mech.destroyed { "x" } else { "" },
                    at.0 / 100.0,
                    at.1 / 100.0
                )
            })
            .collect();
        let statics: Vec<String> = r15t_bound_statics(rt)
            .into_iter()
            .filter_map(|i| {
                rt.world.statics.get(i32::from(i)).map(|s| {
                    format!(
                        "{:#06x}:{}({:.0},{:.0})",
                        0x0400 | i,
                        s.hit_points,
                        s.position.x / 100.0,
                        s.position.z / 100.0
                    )
                })
            })
            .collect();
        println!(
            "#where {} s player ({:.0}, {:.0}) | {} | statics {}",
            tick / TICKS_PER_SECOND,
            me.0 / 100.0,
            me.1 / 100.0,
            row.join(" "),
            statics.join(" ")
        );
    }
}
