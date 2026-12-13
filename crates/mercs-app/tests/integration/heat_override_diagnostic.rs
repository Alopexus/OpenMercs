//! **What overriding a heat shutdown costs, per opportunity.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration heat_override_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! Item 8 changes what happens to a Mech that holds an override above `100`
//! heat, and a flight cannot gauge that any better than it could gauge item
//! 3's selection rule: the pilot sees a Mech that dies, and cannot tell a rule
//! that fired four times from one that fired once. So this holds everything
//! else still — one real chassis out of the archive, the heat pinned in the
//! band, the override held — and counts **per opportunity**: how many ticks of
//! overriding buy an episode, what each episode takes off the centre torso,
//! and which episode kills.
//!
//! It runs both rules. The recovered one is the finding: `random_mod(4000 /
//! delta) < 3` reads a fixed 127-entry table, and **no entry in it wins at any
//! frame rate at or above thirty a second**, so the module's own arm never
//! runs and overriding costs nothing — which is exactly what the owner
//! reported. See `docs/behavior/heat.md`, *The severe band*.

use crate::common::archive;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{HeatOverridePenalty, MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins(penalty: HeatOverridePenalty) -> StandIns {
    StandIns {
        // The shipped balance, because the share is of the **live** maximum
        // and this is the number a pilot will actually meet.
        durability_scale: 2.0,
        spawn_fall_is_harmless: true,
        heat_override_penalty: penalty,
        ..crate::common::stand_ins()
    }
}

/// One episode, as the ledger records it.
struct Episode {
    tick: u32,
    /// Ticks of overriding since the previous episode, or since the start.
    since: u32,
    /// The centre torso's internal structure after it.
    centre: f32,
}

struct Ledger {
    chassis: String,
    maximum: f32,
    /// Rounds the override's walk can see when the hold starts, counted the
    /// way the walk counts them — `MechState::ammunition_in` over every
    /// critical slot carrying an ammunition code. **Not** a sum of the bins:
    /// the point of it is to catch a store the emptying missed.
    rounds: i32,
    episodes: Vec<Episode>,
    dry: u64,
    died_at: Option<u32>,
}

/// What the override's walk would find, totalled over the whole Mech.
///
/// This is the instrument's own control. A laser boat is defined here by what
/// the walk sees, not by what the test emptied, because those came apart once
/// already: see the note in [`hold_the_override`].
fn rounds_the_walk_can_see(mech: &mercs_sim::mech::MechState) -> i32 {
    let mut total = 0;
    for section in 0..mercs_sim::mech::SECTION_COUNT {
        for &code in &mech.critical_slots[section] {
            if u32::from(code) >= 10_000 {
                total += mech.ammunition_in(code).max(0);
            }
        }
    }
    total
}

/// Hold the override above the severe threshold for `ticks` and record what
/// the band does.
///
/// **The heat is pinned rather than fired for**, which is the whole point of
/// an instrument: a real volley would move the heat, the ammunition and the
/// AI's answers all at once, and the count would then be a fact about that
/// fight. Here the only thing that varies is the rule under test.
fn hold_the_override(
    runtime: &mut MissionRuntime,
    chassis: String,
    ticks: u32,
    dry: bool,
) -> Ledger {
    if dry {
        // **A laser boat, out of whatever the archive gave us.** The owner's
        // curve is the rule for a Mech the walk finds no bin on, and the
        // scene's own player chassis may well carry one; emptying the bins is
        // how the instrument gets both cases out of one mission.
        //
        // **Both stores, because the walk reads both.**
        // `MechState::ammunition_in` looks in `ammunition_loads` first and
        // only falls back to `ammunition` when the code is not there, so
        // emptying the bins alone leaves a per-code load standing and the
        // walk still finds it. This instrument did exactly that until
        // 2026-09-20, and the laser boat it printed was the loaded Mech
        // again — two cook-offs before any structure came off, and the
        // curve's first two episodes free. The count below is the guard: a
        // laser boat that reports live rounds is not one.
        for bin in &mut runtime.pilots[0].mech.ammunition {
            bin.rounds = 0;
        }
        // **And the loads the walk reads.** The override's walk looks for a
        // live bin through the critical slots' loads (`ammunition_in`), not
        // the weapons' supply; emptying the supply alone left two loads for
        // the first two episodes to cook off, which is why this failed at
        // five episodes where three were due.
        for load in &mut runtime.pilots[0].mech.ammunition_loads {
            load.rounds = 0;
        }
    }
    let section = mercs_sim::damage::BodyLocation::CenterTorso as usize;
    let maximum = runtime.pilots[0].mech.spec.sections[section].internal;
    let mut ledger = Ledger {
        chassis,
        maximum,
        rounds: rounds_the_walk_can_see(&runtime.pilots[0].mech),
        episodes: Vec::new(),
        dry: 0,
        died_at: None,
    };
    let input = MechInput::default();
    let mut last = 0;
    for tick in 1..=ticks {
        // Above `100` and overriding, every tick, whatever the heat update did
        // with them on the way past.
        runtime.pilots[0].mech.heat.current = 120.0;
        runtime.pilots[0].mech.heat.shutdown_inhibited = true;
        let report = runtime.step(&input);
        ledger.dry += report.heat_override_dry_episodes;
        for _ in 0..report.heat_override_episodes {
            ledger.episodes.push(Episode {
                tick,
                since: tick - last,
                centre: runtime.pilots[0].mech.sections[section].internal,
            });
            last = tick;
        }
        if runtime.pilots[0].mech.destroyed && ledger.died_at.is_none() {
            ledger.died_at = Some(tick);
            break;
        }
    }
    ledger
}

fn print(rule: &str, ledger: &Ledger) {
    println!(
        "\n{rule}: {} — centre torso {:.0} at its live maximum, {} rounds the walk can see",
        ledger.chassis, ledger.maximum, ledger.rounds
    );
    if ledger.episodes.is_empty() {
        println!("  no episodes at all");
    }
    for (ordinal, episode) in ledger.episodes.iter().enumerate() {
        println!(
            "  episode {}  at tick {:>6}  {:>5} ticks on  ({:>5.1} s)  centre torso {:>6.0}  {:>5.1}% left",
            ordinal + 1,
            episode.tick,
            episode.since,
            episode.since as f32 / 181.0,
            episode.centre.max(0.0),
            100.0 * episode.centre.max(0.0) / ledger.maximum,
        );
    }
    match ledger.died_at {
        Some(tick) => println!(
            "  dead at tick {tick} ({:.1} s of overriding), after {} episodes",
            tick as f32 / 181.0,
            ledger.episodes.len()
        ),
        None => println!("  still standing, {} dry episodes", ledger.dry),
    }
}

/// **The owner's curve, measured**, as he sharpened it on 2026-09-11: once is
/// a payable debt, twice is a dangerous risk and the third kills — on a real
/// chassis at the shipped balance, with nothing invented but the share, and
/// the share itself behind a lever so a half can be flown against the third.
///
/// **It prints both ends.** A laser boat pays structure from its first
/// episode; a Mech with live bins spends those first, one an episode, and
/// joins the structure curve when it runs dry. So carrying ammunition buys
/// time under an override and pays for it in bins and in the damage they do
/// where they sit — which keeps the laser boat the one that pays fastest,
/// where the owner pointed.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_override_costs_a_share_of_the_centre_torso_an_episode() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);

    let build = |penalty| {
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins(penalty))
            .expect("assembles")
    };

    // Long enough for two episodes past the one that should kill, so a Mech
    // that survives the curve is visibly surviving rather than un-measured.
    let ticks = 6 * mercs_sim::heat::OVERRIDE_EPISODE_TICKS as u32;

    // **As the mission built him**, ammunition and all. The walk finds a live
    // bin and cooks it off, and since 2026-09-11 that no longer kills him for
    // it: the owner's answer to *should a cooked bin kill?* was **cook the
    // bin, don't kill**, because this project's ammunition explosion always
    // destroys and an ammunition build would otherwise die on its first
    // episode where a laser boat gets three. Printed beside the curve because
    // it is the other end of it.
    let (mut loaded, report) = build(HeatOverridePenalty::CentreTorso);
    let chassis = report.player_chassis.clone();
    let loaded = hold_the_override(&mut loaded, chassis.clone(), ticks, false);
    print(
        "as the mission built him (the recovered ammunition arm)",
        &loaded,
    );

    let (mut shipped, _) = build(HeatOverridePenalty::CentreTorso);
    let shipped = hold_the_override(&mut shipped, chassis.clone(), ticks, true);
    print("a laser boat, centre-torso structure (shipped)", &shipped);

    let (mut classic, _) = build(HeatOverridePenalty::Classic);
    let classic = hold_the_override(&mut classic, chassis, ticks, true);
    print(
        "a laser boat, the module's own arm (MERCS_HEAT_OVERRIDE=classic)",
        &classic,
    );

    // **The control comes before the measurement.** Every assertion below is
    // about a Mech the walk finds no ammunition on, so if the walk can still
    // see a round the numbers are about something else and saying so is more
    // use than a failing count. This is not hypothetical: it is what the
    // instrument was doing, and it cost the curve its first two episodes.
    assert_eq!(
        shipped.rounds, 0,
        "the laser boat is not dry: the walk can still see {} rounds, so what follows is the loaded curve under the laser boat's name",
        shipped.rounds
    );
    assert_eq!(
        classic.rounds, 0,
        "the module's-arm run is not dry either: {} rounds",
        classic.rounds
    );

    let expected = (1.0 / mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE).ceil() as usize;
    assert_eq!(
        shipped.episodes.len(),
        expected,
        "episode {expected} should be the last one there is"
    );
    for (ordinal, episode) in shipped.episodes.iter().enumerate() {
        assert_eq!(
            episode.since,
            mercs_sim::heat::OVERRIDE_EPISODE_TICKS as u32,
            "episode {} came at the wrong interval",
            ordinal + 1
        );
    }
    let penultimate = shipped.episodes[expected - 2].centre;
    assert!(
        penultimate > 0.0 && penultimate <= 0.4 * shipped.maximum,
        "the episode before the last should leave a dire condition, not a comfortable one: {penultimate:.0} of {:.0}",
        shipped.maximum
    );
    assert!(
        shipped.died_at.is_some(),
        "the last episode should have killed it"
    );

    // And the recovery: the module's trial cannot be won, so nothing happens
    // at all. This is the answer to *overriding costs nothing*.
    assert!(
        classic.episodes.is_empty() && classic.died_at.is_none(),
        "the recovered trial fired, which the 127-entry table should not allow"
    );

    // **The other end of the curve.** A loaded Mech cooks a bin an episode and
    // keeps going until it runs out of bins, at which point it joins the
    // structure curve — so it should outlast a single episode, which is what
    // it did not do before the owner's call.
    if !loaded.episodes.is_empty() {
        assert!(
            loaded.episodes.len() > 1 || loaded.died_at.is_none(),
            "an ammunition build died on its first episode: the cook-off is killing again"
        );
    }
}
