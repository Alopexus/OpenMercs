//! **What each combat manoeuvre does with the drive, per opportunity.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration manoeuvre_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! Item 5 changes what an actor **decides**, and a flight cannot gauge that —
//! item 3 is the precedent and *difficult to measure the difference* is the
//! report it got. So this holds a real mission still and counts, for every arm,
//! how many opportunities it had and whether it wrote a drive command on each.
//!
//! **The change it exists to measure is an absence.** Arms 4 and 11 write no
//! drive at all, so an actor in one coasts on the previous arm's command. From
//! outside, an actor coasting and an actor commanded to the same value are
//! identical — the only way to see the rule is to count the opportunities where
//! the write did not happen. See `mercs_sim::manoeuvre::holds_its_drive`.
//!
//! **And the second test here is a corpus census rather than a run**, because
//! an arm the shipped data cannot reach is not measured by running one mission
//! harder. Which arms an actor may draw is settled by its raw class before a
//! tick happens, so the census reads the class off every spawn's own chassis
//! and counts them against the actors this project builds from them. That gap
//! is the answer for manoeuvre 13: the archive authors thirty-two spawns whose
//! table reaches it and this project builds none of them.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        durability_scale: 2.0,
        spawn_fall_is_harmless: true,
        ..crate::common::stand_ins()
    }
}

/// **Every arm's ledger over one real mission**, and the identity that ties the
/// holding arms to the rule.
///
/// The counts come from the step report rather than from sampling the actors,
/// and that is the finding this test was built on: an arm that abandons on the
/// tick it runs has already been cleared by the time a caller could look, so a
/// census taken after the step misses exactly the short arms — and **arm 4 is
/// one of them**, because it ends itself as soon as the gap is open. The first
/// version of this test counted zero holding steps where the runtime counted
/// four.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn each_manoeuvre_arm_is_counted_per_opportunity() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    measure_actors(&bytes, &mut runtime, &report);
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);

    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(20_000);
    let input = MechInput::default();
    let mut arms = [0u64; mercs_sim::manoeuvre::ARM_COUNT];
    let mut held = 0u64;
    let mut patrol_legs = 0u64;
    let mut patrol_returns = 0u64;
    let mut jump_steps = 0u64;
    let mut jump_follow_ups = 0u64;
    let mut jump_gate = [0u64; 6];
    let mut nav_repicks = [0u64; 2];
    let mut marker_crosses = 0u64;
    let mut markers_planted = 0u64;
    let mut markers_released = 0u64;
    let mut nav_arrivals = 0u64;
    let mut nav_advances = 0u64;
    let mut last_resorts = 0u64;
    let mut withdrawals = 0u64;
    let mut suicide_runs = 0u64;
    let mut self_destructs = 0u64;

    for _ in 0..ticks {
        let step = runtime.step(&input);
        held += step.manoeuvre_drives_held;
        patrol_legs += step.manoeuvre_patrol_legs;
        patrol_returns += step.manoeuvre_patrol_returns;
        jump_steps += step.manoeuvre_jump_steps;
        jump_follow_ups += step.manoeuvre_jump_follow_ups;
        for (stage, count) in step.manoeuvre_jump_gate.iter().enumerate() {
            jump_gate[stage] += count;
        }
        for (stage, count) in step.manoeuvre_nav_repicks.iter().enumerate() {
            nav_repicks[stage] += count;
        }
        marker_crosses += step.manoeuvre_marker_crosses;
        markers_planted += step.manoeuvre_markers_planted;
        markers_released += step.manoeuvre_markers_released;
        nav_arrivals += step.manoeuvre_nav_arrivals;
        nav_advances += step.manoeuvre_nav_advances;
        last_resorts += step.manoeuvre_last_resorts;
        withdrawals += step.manoeuvre_withdrawals;
        suicide_runs += step.manoeuvre_suicide_runs;
        self_destructs += step.self_destructs;
        for (arm, count) in step.manoeuvre_steps.iter().enumerate() {
            arms[arm] += count;
        }
    }

    let total: u64 = arms.iter().sum();
    // **Whether these actors could jump at all**, which is what
    // `StandIns::ai_actors_have_jump_jets` stands in for: the rating is
    // authored per chassis and this project already decodes it.
    let jets: Vec<String> = runtime
        .ai
        .iter()
        .map(|actor| format!("{}", actor.mech.spec.jump))
        .collect();
    // **And which table each actor draws from**, because that is what decides
    // whether an arm is reachable at all on this scene. A run cannot report an
    // arm nobody can select, and the difference between *never selected* and
    // *not built* is the one this whole item turns on.
    let classes: Vec<String> = runtime
        .ai
        .iter()
        .map(|actor| format!("{}", actor.mech.spec.actor_class))
        .collect();
    println!("{scene}, {ticks} ticks, {} actors", runtime.ai.len());
    println!("  authored jump ratings: [{}]", jets.join(", "));
    println!("  raw actor classes:    [{}]", classes.join(", "));
    // **What can_jump actually reads**, which is not the rating: the thrust is
    // derived from it at construction and is what a lost jet or a dead gyro
    // takes away.
    let thrust: Vec<String> = runtime
        .ai
        .iter()
        .map(|actor| format!("{:.4}", actor.mech.jump_acceleration))
        .collect();
    println!("  jump thrust:          [{}]", thrust.join(", "));
    println!("  arm   opportunities    share   writes a drive?");
    for (arm, count) in arms.iter().enumerate() {
        if *count == 0 {
            continue;
        }
        let share = 100.0 * *count as f64 / total.max(1) as f64;
        let holds = mercs_sim::manoeuvre::holds_its_drive(arm as i16);
        println!(
            "  {arm:>3}   {count:>13}   {share:>5.1}%   {}",
            if holds { "no — it holds" } else { "yes" }
        );
    }
    println!("  {total} manoeuvre steps, {held} of them holding");
    println!("  patrol: {patrol_legs} legs planted, {patrol_returns} returns to the enemy");
    println!("  jump: {jump_steps} arm steps, {jump_follow_ups} close jumps queued behind one",);
    println!(
        "  last resort: {last_resorts} opportunities, {withdrawals} withdrawals, \
{suicide_runs} suicide runs, {self_destructs} Mechs destroyed by their own"
    );
    println!(
        "  navigator: {nav_arrivals} arrivals, {nav_advances} of them stepping the cursor, \
{marker_crosses} crosses planted, {markers_planted} markers allocated, \
{markers_released} released"
    );
    println!(
        "  navigator re-pick: {} timers came round, {} of them re-scattered",
        nav_repicks[0], nav_repicks[1]
    );
    for (stage, label) in [
        "selections asked",
        "the enemy is an actor",
        "the actor could jump",
        "something to jump over",
        "clear at the target's height",
        "took the jump",
    ]
    .iter()
    .enumerate()
    {
        println!("  jump gate: {:>8}   {label}", jump_gate[stage]);
    }

    assert!(total > 0, "no actor ran a manoeuvre at all");

    // **The identity.** Every step of a holding arm declines the drive write and
    // nothing else does, so the two numbers are the same quantity reached two
    // ways. A divergence means the rule and the counter have come apart.
    let holding: u64 = arms
        .iter()
        .enumerate()
        .filter(|(arm, _)| mercs_sim::manoeuvre::holds_its_drive(*arm as i16))
        .map(|(_, count)| *count)
        .sum();
    assert_eq!(
        holding, held,
        "holding arms ran {holding} times but {held} steps declined the drive"
    );

    // **The patrol's identity**, which is the shape of the holding arms' one:
    // an arrival is the only thing that moves either counter, so neither can
    // move on a scene where the arm never runs, and where it does run the two
    // alternate per actor — so the legs lead the returns and never by more than
    // the number of actors that could be mid-leg.
    // **The gate's ledger only ever narrows**, which is the identity that
    // keeps the four counters honest: each stage is a subset of the one before
    // it, so a stage that outran its predecessor means a counter has drifted
    // from the condition it is supposed to be reporting.
    for stage in 1..jump_gate.len() {
        assert!(
            jump_gate[stage] <= jump_gate[stage - 1],
            "the jump gate's stage {stage} ran {} times against {} before it",
            jump_gate[stage],
            jump_gate[stage - 1]
        );
    }
    // And nothing reaches a jump arm without the gate or a queued request
    // having put it there.
    assert_eq!(
        jump_steps == 0,
        arms[5] + arms[9] == 0,
        "jump steps and jump arms disagree"
    );

    // **The last resort's own identity.** An actor that is not out of
    // ammunition never reaches the block, so nothing downstream of it can move
    // without it; and everything it asks for is one of its three answers.
    assert!(
        withdrawals + suicide_runs <= last_resorts,
        "{withdrawals} withdrawals and {suicide_runs} suicide runs out of \
{last_resorts} opportunities"
    );
    assert!(
        self_destructs <= arms[6].max(suicide_runs),
        "{self_destructs} Mechs blew themselves up without running the arm that does it"
    );

    // **The navigator's identities, and all four are the shape of the patrol's.**
    // Nothing but manoeuvre 12 moves any of these counters, so on a scene that
    // never selects it — which is every scene, see the census below — all five
    // have to be flat. Where it does run, the re-pick's second counter is a
    // subset of its first and an advance cannot happen without an arrival.
    if arms[mercs_sim::manoeuvre::NAVIGATOR as usize] == 0 {
        assert_eq!(
            (
                nav_arrivals,
                nav_advances,
                marker_crosses,
                markers_planted,
                nav_repicks[0]
            ),
            (0, 0, 0, 0, 0),
            "nothing ran the navigator, so nothing can have planted a waypoint"
        );
    }
    assert!(
        nav_repicks[1] <= nav_repicks[0],
        "the navigator re-scattered {} times on {} timers",
        nav_repicks[1],
        nav_repicks[0]
    );
    assert!(
        nav_advances <= nav_arrivals,
        "{nav_advances} cursor steps out of {nav_arrivals} arrivals"
    );
    // Four markers a cross unless the 128-slot table ran out, and a release can
    // never give back more than was planted.
    assert!(markers_planted <= marker_crosses * 4);
    assert!(markers_released <= markers_planted);

    let patrolled = arms[13];
    if patrolled == 0 {
        assert_eq!(
            (patrol_legs, patrol_returns),
            (0, 0),
            "nothing ran the patrol, so nothing can have planted a leg of it"
        );
    } else {
        assert!(
            patrol_returns <= patrol_legs
                && patrol_legs - patrol_returns <= runtime.ai.len() as u64,
            "the patrol alternates: {patrol_legs} legs against {patrol_returns} returns"
        );
    }
}

/// **Did an AI Mech actually leave the ground**, per actor, over a real
/// mission.
///
/// The owner flew `lut4scn1` and saw no AI Mech jump. This is the instrument
/// that answers that directly, and it is a different question from the one the
/// jump gate's ledger answers: the gate reports whether manoeuvre 9 was ever
/// *selected*, and **four of the fourteen arms work the jets**, two of them
/// from their initialiser. So an actor can jump without the gate ever passing.
///
/// What is counted per actor is the whole chain, in the order it has to hold:
/// the chassis has thrust, some arm asked for the jets, the Mech had charge to
/// spend, and the body actually left its support. A run where the last of those
/// is zero and an earlier one is not says exactly which link is missing.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn whether_any_ai_mech_leaves_the_ground() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    measure_actors(&bytes, &mut runtime, &report);
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);

    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(20_000);
    let input = MechInput::default();

    #[derive(Default, Clone)]
    struct Ledger {
        thrust: f32,
        commanded: u64,
        fired: u64,
        airborne: u64,
        /// **How high a burn actually took it**, measured from where it stood
        /// when the jets lit to the highest it got before the ground had it
        /// again.
        ///
        /// Measured this way rather than against the actor's spawn height
        /// because that counts walking uphill: on `lut4scn1` an actor that
        /// never fires its jets still shows four thousand units of "climb"
        /// against where it started.
        peak_jump: f32,
        peak_rise: f32,
        burn_from: Option<f32>,
        /// The tick the jets first fired, which is what a flight needs: a
        /// pilot has to be watching the right Mech at the right moment.
        first_fired: Option<u32>,
        /// What coming down cost. An arm that holds the jets for its whole
        /// deadline leaves the actor high, and the fall is charged.
        landing_damage: f32,
        landings: u64,
        arms_while_commanded: std::collections::BTreeSet<i16>,
        arms_run: std::collections::BTreeSet<i16>,
    }

    let mut ledgers: Vec<Ledger> = runtime
        .ai
        .iter()
        .map(|actor| Ledger {
            thrust: actor.mech.jump_acceleration,
            ..Ledger::default()
        })
        .collect();
    let mut previous_height: Vec<f32> = runtime
        .ai
        .iter()
        .map(|actor| actor.mech.position.y)
        .collect();
    for tick in 0..ticks {
        runtime.step(&input);
        for (index, actor) in runtime.ai.iter().enumerate() {
            let ledger = &mut ledgers[index];
            if actor.manoeuvre.running() {
                ledger.arms_run.insert(actor.manoeuvre.current);
            }
            if actor.input.jump {
                ledger.commanded += 1;
                if actor.manoeuvre.running() {
                    ledger.arms_while_commanded.insert(actor.manoeuvre.current);
                }
            }
            // **Measured off the position, not the motion axis, and only
            // while the jets are lit.** A climbing Mech holds its terminal rate
            // with the axis reading zero, because the settle writes the height
            // and the axis is what the integration consumed — sampling the axis
            // reports nothing at all for a jump that is plainly happening. And
            // sampling every tick reports the terrain instead: on this scene an
            // actor that never fires its jets walks uphill at twice the rate a
            // jump climbs.
            if actor.mech.jets_firing {
                let rise = actor.mech.position.y - previous_height[index];
                if rise > ledger.peak_rise {
                    ledger.peak_rise = rise;
                }
            }
            if actor.mech.jets_firing {
                ledger.fired += 1;
                ledger.first_fired.get_or_insert(tick);
                ledger.burn_from.get_or_insert(actor.mech.position.y);
            }
            if let Some(from) = ledger.burn_from {
                let climb = actor.mech.position.y - from;
                if climb > ledger.peak_jump {
                    ledger.peak_jump = climb;
                }
                if actor.mech.supported && !actor.mech.jets_firing {
                    ledger.burn_from = None;
                }
            }
            if let Some(damage) = actor.mech.last_landing_damage {
                ledger.landing_damage += damage;
                ledger.landings += 1;
            }
            previous_height[index] = actor.mech.position.y;
            if !actor.mech.supported {
                ledger.airborne += 1;
            }
        }
    }

    // **What a jump can possibly be worth here**, which is a property of the
    // map and not of the AI: the net vertical acceleration reaches zero at
    // `climb_divisor / 3620` units a tick, and the divisor is a `PLNT` field.
    let ceiling = runtime.ai.first().map_or(0.0, |actor| {
        mercs_sim::movement::classic_terminal_climb(actor.mech.climb_divisor)
    });
    println!("{scene}, {ticks} ticks, {} actors", runtime.ai.len());
    println!(
        "  this map's climb ceiling: {ceiling:.3} units a tick, so a five-second burn is worth {:.0}",
        ceiling * 0x389 as f32
    );
    println!(
        "  actor  thrust  commanded  jets fired  jump height  peak rise  airborne  first fired  landing damage  asked by  arms run"
    );
    for (index, ledger) in ledgers.iter().enumerate() {
        let asked: Vec<String> = ledger
            .arms_while_commanded
            .iter()
            .map(i16::to_string)
            .collect();
        let ran: Vec<String> = ledger.arms_run.iter().map(i16::to_string).collect();
        let when = ledger
            .first_fired
            .map_or_else(|| "never".to_string(), |tick| format!("{tick}"));
        println!(
            "  {index:>5}  {:>6.4}  {:>9}  {:>10}  {:>10.0}  {:>8.2}  {:>8}  {when:>11}  {:>7.1} over {:<3}  {:>8}  [{}]",
            ledger.thrust,
            ledger.commanded,
            ledger.fired,
            ledger.peak_jump,
            ledger.peak_rise,
            ledger.airborne,
            ledger.landing_damage,
            ledger.landings,
            format!("[{}]", asked.join(", ")),
            ran.join(", ")
        );
    }
    // **The control: the player's own Mech, on the same map, holding jump.**
    // It separates "the AI's jets are not reaching the physics" from "a jump in
    // a mission does not lift anybody", and those want different fixes.
    //
    // **On its own assembly, and that is not fastidiousness.** Run against the
    // runtime the loop above left behind it measures nothing: twenty thousand
    // ticks into a fight the player is dead, `piloted` is false, and the jump
    // command never forms — the first version of this read `firing=false` with
    // the fuel untouched and called it a failure to lift.
    let (mut control, control_report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    measure_actors(&bytes, &mut control, &control_report);
    world::assemble(&bytes, &closure).install(&mut control, &control_report.statics);
    // The reactor has to be up before a jump command forms at all.
    while !control.pilots[0].mech.power.running() {
        control.step(&MechInput::default());
    }
    // The scene's own player Mech may carry no jets; it is given the same
    // thrust the jumping actors have, because what is compared is the world's
    // treatment of a climb and not two loadouts.
    if control.pilots[0].mech.jump_acceleration == 0.0 {
        control.pilots[0].mech.jump_acceleration = 0.1184;
        control.pilots[0].mech.jump_fuel = mercs_sim::movement::JUMP_FUEL_CAPACITY;
    }
    let player_thrust = control.pilots[0].mech.jump_acceleration;
    let player_from = control.pilots[0].mech.position.y;
    let mut player_peak = 0.0f32;
    let mut player_airborne = 0u64;
    let mut player_fired = 0u64;
    let held = MechInput {
        jump: true,
        ..MechInput::default()
    };
    for _ in 0..0x389 {
        control.step(&held);
        let climb = control.pilots[0].mech.position.y - player_from;
        if climb > player_peak {
            player_peak = climb;
        }
        if !control.pilots[0].mech.supported {
            player_airborne += 1;
        }
        if control.pilots[0].mech.jets_firing {
            player_fired += 1;
        }
    }
    println!(
        "  the player, thrust {player_thrust:.4}, holding jump for a five-second burn: \
{player_peak:.0} units, {player_airborne} ticks airborne, {player_fired} firing"
    );
    assert!(
        player_fired > 0,
        "the control never commanded a jump, so it measures nothing"
    );

    let capable = ledgers.iter().filter(|l| l.thrust.abs() > 0.0).count();
    let jumped = ledgers.iter().filter(|l| l.fired > 0).count();
    let climbed = ledgers.iter().filter(|l| l.peak_jump > 100.0).count();
    println!(
        "  {capable} of {} could jump, {jumped} fired their jets, {climbed} left the ground",
        ledgers.len()
    );
    // **How often a pilot would see one**, which is the number the flight
    // report wanted: jumps per minute of mission across the whole force.
    let burns: u64 = ledgers
        .iter()
        .filter_map(|ledger| ledger.first_fired.map(|_| 1))
        .sum();
    let seconds = f64::from(ticks) / f64::from(mercs_sim::movement::HEADING_TICKS_PER_SECOND);
    println!("  {burns} actors jumped at least once over {seconds:.0} seconds of mission");

    // **The chain, asserted link by link**, so a zero anywhere says which one
    // broke rather than just that nothing happened.
    for (index, ledger) in ledgers.iter().enumerate() {
        if ledger.thrust.abs() <= 0.0 {
            assert_eq!(
                ledger.fired, 0,
                "actor {index} has no jump thrust and fired its jets anyway"
            );
        }
        if ledger.fired == 0 {
            assert_eq!(
                ledger.peak_jump, 0.0,
                "actor {index} gained height on a burn it never made"
            );
        }
        // **A climb has to come with a rise.** The two are measured the same
        // way a tick apart, so a jump height with no per-tick rise behind it
        // would mean the height came from the ground under the actor rather
        // than from its jets.
        if ledger.peak_jump > 100.0 {
            assert!(
                ledger.peak_rise > 0.0,
                "actor {index} gained {} units without ever rising",
                ledger.peak_jump
            );
        }
        assert!(
            ledger.fired <= ledger.commanded,
            "actor {index} fired its jets on {} ticks having been asked on {}",
            ledger.fired,
            ledger.commanded
        );
        // Every arm that asks for the jets is one of the four that do. A fifth
        // would mean a write has escaped the arms that own it.
        for arm in &ledger.arms_while_commanded {
            assert!(
                matches!(*arm, 4 | 5 | 9 | 11),
                "actor {index} had the jets commanded while running arm {arm}"
            );
        }
    }
}

/// **Which arms the shipped missions can reach at all**, settled before a tick
/// is run — and the gap between what the archive spawns and what this project
/// builds.
///
/// An actor's manoeuvre table is chosen by its raw `GP` class, so the set of
/// arms it may ever draw is a property of the spawn record rather than of the
/// fight that follows. That distinction is the one item 5 keeps running into:
/// the soak's own scene never leaves arms 0, 1, 2, 3 and 8, and reading that as
/// *these arms are rare* rather than *this scene cannot select them* is what
/// makes a half-built arm look like a working one.
///
/// **The classes are counted off the archive's own `GP` chunks and not off the
/// assembled runtime**, which is the trap this test was written the wrong way
/// round once already: `mission_runtime::actor_mechs` drops every spawn whose
/// class is not `1`, so a census over `runtime.ai` reports class 1 everywhere
/// and proves only that the filter is there.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_scene_reports_which_manoeuvre_tables_it_can_draw_from() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);

    // The raw class of a chassis resource, from its own `GP\0\0` chunk. The
    // model-definition lookup `actor_data_from_bwd` also needs is not wanted
    // here, and asking for it would drop chassis whose `MGEO` is absent.
    let class_of = |chassis: &str| -> Option<i32> {
        let key = resources
            .keys()
            .find(|name| name.eq_ignore_ascii_case(chassis))?;
        let content = resources.get(key)?;
        let file = mercs_formats::bwd::parse(content).ok()?;
        let records = mercs_formats::bwd::actor_class_records(content, &file).ok()?;
        records.first().map(|record| record.class as i32)
    };

    let mut spawns_of_class: std::collections::BTreeMap<i32, usize> = Default::default();
    let mut scenes_of_class: std::collections::BTreeMap<i32, Vec<String>> = Default::default();
    let mut built_of_class: std::collections::BTreeMap<i32, usize> = Default::default();
    // **And whether any of them can ever run out of ammunition**, which is the
    // gate on the last resort and so on manoeuvre 6 and the withdrawal. A Mech
    // of energy weapons alone never can, however long a mission runs.
    let mut could_run_dry = 0usize;
    let mut all_energy = 0usize;
    // **How high a jump can go, per map.** Keyed in thousandths so the rate
    // can be a map key; the spread is the point, not the precision.
    let mut ceilings: std::collections::BTreeMap<i64, usize> = Default::default();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let mut here: std::collections::BTreeSet<i32> = Default::default();
        for member in &groups.members {
            let Some(class) = class_of(&member.chassis_resource) else {
                continue;
            };
            *spawns_of_class.entry(class).or_default() += 1;
            here.insert(class);
        }
        for class in here {
            scenes_of_class
                .entry(class)
                .or_default()
                .push(scene.clone());
        }
        if let Some((runtime, _)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        {
            if let Some(first) = runtime.ai.first() {
                let ceiling = mercs_sim::movement::classic_terminal_climb(first.mech.climb_divisor);
                *ceilings
                    .entry((f64::from(ceiling) * 1_000.0).round() as i64)
                    .or_default() += 1;
            }
            for actor in &runtime.ai {
                *built_of_class
                    .entry(actor.mech.spec.actor_class)
                    .or_default() += 1;
                let energy = |slot: &mercs_sim::weapons::WeaponSlot| {
                    slot.mount
                        .catalog_index
                        .is_none_or(|class| !mercs_sim::ammunition::needs_a_bin(class))
                };
                if actor.mech.slots.is_empty() {
                    continue;
                }
                if actor.mech.slots.iter().all(energy) {
                    all_energy += 1;
                } else {
                    could_run_dry += 1;
                }
            }
        }
    }

    println!("{} mission scenes", scenes.len());
    println!("  climb ceiling   scenes   a five-second burn is worth");
    for (ceiling, count) in &ceilings {
        let rate = *ceiling as f64 / 1_000.0;
        let units = rate * f64::from(0x389);
        println!("  {rate:>13.3}   {count:>6}   {units:>.0} units");
    }
    println!("  class   spawns   scenes   built here   arms its table can draw");
    for (class, spawns) in &spawns_of_class {
        let table = mercs_sim::manoeuvre::table_for(*class, false);
        let ids: Vec<String> = table.rows.iter().map(|row| row.id.to_string()).collect();
        println!(
            "  {class:>5}   {spawns:>6}   {:>6}   {:>10}   [{}]",
            scenes_of_class.get(class).map_or(0, Vec::len),
            built_of_class.get(class).copied().unwrap_or(0),
            ids.join(", ")
        );
    }

    // **Where the patrol could run.** An arm reachable only from the
    // aircraft-and-vehicle table needs a scene that spawns one, and this says
    // in one number whether the archive has any and whether this project
    // builds them.
    let patrols_from = |class: i32| {
        mercs_sim::manoeuvre::table_for(class, false)
            .rows
            .iter()
            .any(|row| row.id == 13)
    };
    let authored: usize = spawns_of_class
        .iter()
        .filter(|(class, _)| patrols_from(**class))
        .map(|(_, spawns)| *spawns)
        .sum();
    let built: usize = built_of_class
        .iter()
        .filter(|(class, _)| patrols_from(**class))
        .map(|(_, count)| *count)
        .sum();
    println!("  spawns whose table reaches the patrol: {authored} authored, {built} built here");
    println!(
        "  actors that could ever run dry: {could_run_dry}, against {all_energy} \
carrying energy weapons alone"
    );

    assert!(!spawns_of_class.is_empty(), "no spawn resolved a class");
}

/// **Which arms any table can reach at all**, which is the question four of
/// item 5's eight arms turned out to answer *no* to — each for a different
/// reason, and each only after the arm had been built and measured at zero.
///
/// This is a census over the shipped tables rather than a run, because a run
/// cannot report an arm nobody can select and *never selected* and *not built*
/// look identical from a ledger. It needs no archive.
///
/// **Manoeuvre 12 is the emptiest case of the five.** Arm 13 at least has a
/// table row and is unreachable only because this project builds no non-Mech
/// actor; arm 9's route is a pre-draw gate; arm 5's is a queued request; arm
/// 6's is the dry-Mech block. Arm 12 has **no row in any table**, in the
/// original as much as here.
///
/// The second half of the finding is not in this crate's reach and is recorded
/// where it was made: the pending-request field `+0x1C8` is the only other
/// thing the selection takes outright, and a byte-level scan of `.text` for its
/// displacement accounts for every one of its fifteen references — the values
/// written are `0`, `4`, `5`, `0xA`, `0xB`, the withdrawal `-2`, and one
/// computed value that is `-2` or `6`. See
/// `mercs_sim::manoeuvre::NOTHING_SELECTS_THE_NAVIGATOR`.
#[test]
fn no_shipped_table_can_reach_the_navigator() {
    use mercs_sim::manoeuvre::{ARM_COUNT, NAVIGATOR, TABLES};

    let mut reachable = [false; ARM_COUNT];
    let mut as_a_successor = [false; ARM_COUNT];
    let mut in_an_opening_draw = [false; ARM_COUNT];
    for table in TABLES {
        for row in table.rows {
            if let Ok(id) = usize::try_from(row.id)
                && id < ARM_COUNT
            {
                reachable[id] = true;
            }
            for successor in row.successors {
                if let Ok(id) = usize::try_from(*successor)
                    && id < ARM_COUNT
                {
                    as_a_successor[id] = true;
                }
            }
        }
        for row in table.opening_rows() {
            if let Ok(id) = usize::try_from(row.id)
                && id < ARM_COUNT
            {
                in_an_opening_draw[id] = true;
            }
        }
    }

    println!("  arm   in a table   an opening draw   somebody's successor");
    for arm in 0..ARM_COUNT {
        println!(
            "  {arm:>3}   {:>10}   {:>15}   {:>20}",
            reachable[arm], in_an_opening_draw[arm], as_a_successor[arm]
        );
    }

    let navigator = usize::try_from(NAVIGATOR).expect("the arm id is not negative");
    assert!(
        !reachable[navigator],
        "a table names manoeuvre 12, so the read that says nothing selects it is wrong"
    );
    assert!(!as_a_successor[navigator]);
    assert!(!in_an_opening_draw[navigator]);
    // And the arms either side of it, so a mistake in the census itself shows
    // up as everything being unreachable rather than as the one answer wanted.
    assert!(reachable[11] && reachable[13]);
    assert!(as_a_successor[13] && as_a_successor[6]);

    // **And the census turned up a fifth arm with no route through the draw**,
    // which is not what it was written to find. Manoeuvres 9, 10 and 11 are in
    // the Mech table and are in **no successor list and no opening draw**, so
    // the table cannot reach any of them either:
    //
    // - 9 has the pre-draw jump gate, built;
    // - 10 has the forced unstick, built;
    // - **11 has neither, and this project has nothing that asks for it.** Its
    //   only route in the module is a request written at `0x10065292` by
    //   `0x10064F91`, a routine the weapon dispatch calls in three places: it
    //   reads the actor's skill bit 2, draws `random_mod(3)`, and on a refused
    //   line of fire asks for manoeuvre `0xB` with a drawn parameter, falling
    //   back to a request for `4`. That is an evasion request driven by
    //   shooting, it is a sixth route into the selector, and it is **not
    //   built**. So arm 11 is reachable in the original and unreachable here,
    //   which is a different statement from the one the handover carries.
    //
    // This is recorded rather than fixed: it is another arm's route and a new
    // mechanism in the weapon dispatch. See the handover.
    for arm in [9, 10, 11] {
        assert!(
            reachable[arm],
            "manoeuvre {arm} should be in the Mech table"
        );
        assert!(
            !as_a_successor[arm] && !in_an_opening_draw[arm],
            "manoeuvre {arm} is reachable through the draw, so it needs no route of its own"
        );
    }
    // The tail of the table is out of the opening draw, which is what makes the
    // teardown's memory of the last arm load-bearing.
    assert!(!in_an_opening_draw[9] && !in_an_opening_draw[6]);
}
