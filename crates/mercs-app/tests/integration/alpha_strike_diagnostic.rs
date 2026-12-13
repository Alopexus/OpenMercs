//! **What the alpha strike actually changes**, measured rather than flown.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration alpha_strike_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! Pilot records 2, 3 and 4 select `0x10005A23` instead of the common
//! `0x10005864`, and the difference is a *decision rule*: mark the set that
//! fits inside one accumulated heat budget and hold fire when it does not,
//! rather than pick the first slot whose own shot fits. Built 2026-09-11 and
//! written up in [AI weapon decisions](../../../docs/behavior/ai-weapon-decisions.md).
//!
//! **A flight cannot measure that.** The owner flew it and reported it hard to
//! gauge, which is the correct report: two runs of the same mission diverge
//! from the first draw, so what a pilot sees is one sample of a fight and not
//! the rule that produced it. This runs each scene twice over
//! `MissionRuntime::ai_alpha_strike` and reports both halves of the answer.
//!
//! # The two halves, and why the second one needs the first
//!
//! **The decision statistics are stream-independent.** How often the routine
//! was asked, how often it withheld the shot, how often it withheld it
//! *because the set would not fit*, and how many weapons it marked when it did
//! fire — none of those depend on how the fight went, because they are counted
//! per opportunity rather than per run.
//!
//! **The outcome statistics are not.** The alpha strike consumes no random
//! draws where the common path consumes one per candidate examined, so the two
//! runs re-phase the shared stream immediately and every later decision in the
//! mission differs. The damage and shot counts below are therefore *one sample
//! each*, and they are reported because the size of the change matters, not
//! because either number is repeatable. The decision statistics beside them are
//! what to read.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

/// The scenes walked: three that place a `mode`-1 or `mode`-2 pilot and two
/// that do not, so the report says plainly where the routine is reached.
const SCENES: [&str; 5] = ["bet3scn1", "gra3scn1", "dou1scn1", "sol4scn1", "lut4scn1"];

/// Long enough for a lance to close and trade, as `mission_fight` uses.
const TICKS: u32 = 40_000;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The client's own settings, so the numbers are the shipped game's.
fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        // **Converged, because the shipped game is.** The AI's vertical aim and
        // its closing aim ride this lever, and measuring the weapon selection
        // under a policy no pilot plays would answer a question nobody asked.
        convergence: mercs_sim::convergence::Convergence::Converged,
        ..crate::common::stand_ins()
    }
}

/// What one run of one scene under one setting produced.
#[derive(Debug, Default, Clone, Copy)]
struct Run {
    /// Firing opportunities the weapon selection was asked for.
    selections: u64,
    /// Of those, the ones that withheld the shot.
    holds: u64,
    /// Of those, the ones that took the alpha strike at all.
    alpha_strikes: u64,
    /// Of those, the ones abandoned on the accumulated heat budget.
    heat_holds: u64,
    /// Slots marked into the fire group, across every alpha strike.
    marked: u64,
    /// Alpha strikes that marked something and took the shot.
    alpha_fired: u64,
    /// Shots the AI emitted.
    ai_fired: u64,
    /// Damage the player's Mech lost over the run, armour and structure.
    player_lost: f32,
    /// Actors destroyed by the end.
    actors_destroyed: usize,
    /// The hottest any AI actor got.
    peak_ai_heat: f32,
    /// How near the accumulated heat budget ever came to biting, as a fraction
    /// of the pilot's tolerance. See
    /// `StepReport::alpha_strike_heat_closest`.
    heat_closest: f32,
    /// Slots that passed the range band, across every alpha strike: the pool
    /// the marked set is drawn from.
    in_band: u64,
}

/// Every section's armour and structure still on the player, which the damage
/// figure is the fall in.
fn player_remaining(runtime: &MissionRuntime) -> f32 {
    runtime.pilots[0]
        .mech
        .sections
        .iter()
        .map(|section| section.front_armor + section.rear_armor + section.internal)
        .sum()
}

fn run_scene(bytes: &[u8], scene: &str, alpha_strike: bool) -> Option<(Run, Vec<(u8, i32)>)> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.ai_alpha_strike = alpha_strike;

    let pilots: Vec<(u8, i32)> = runtime
        .ai
        .iter()
        .map(|actor| {
            let index = actor.config.pilot_index;
            (index, mercs_sim::pilot::record(index).mode)
        })
        .collect();

    // **The player stands still and holds fire**, which is the whole point: a
    // scripted pilot is a second variable, and what is being measured is what
    // the AI does. The actors still engage, because being shot at is not what
    // makes them engage.
    let idle = MechInput::default();
    let opened = player_remaining(&runtime);
    let mut run = Run::default();
    for _ in 0..TICKS {
        let step = runtime.step(&idle);
        run.selections += step.weapon_selections;
        run.holds += step.weapon_holds;
        run.alpha_strikes += step.alpha_strikes;
        run.heat_holds += step.alpha_strike_holds_on_heat;
        run.marked += step.alpha_strike_marked;
        run.alpha_fired += step.alpha_strike_fired;
        run.ai_fired += step.ai_fired;
        // Both are whole-run figures rather than per-step increments: a
        // high-water mark and a running total.
        run.heat_closest = step.alpha_strike_heat_closest;
        run.in_band = step.alpha_strike_in_band;
        for actor in &runtime.ai {
            run.peak_ai_heat = run.peak_ai_heat.max(actor.mech.heat.current);
        }
    }
    run.player_lost = opened - player_remaining(&runtime);
    run.actors_destroyed = runtime.ai.iter().filter(|a| a.mech.destroyed).count();
    Some((run, pilots))
}

fn per_cent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        100.0 * part as f64 / whole as f64
    }
}

/// **The comparison, scene by scene.**
///
/// Asserts only the two things that would make the report meaningless: that
/// somewhere in the corpus the routine is reached at all, and that where it is
/// reached it changes the decision. Everything else is printed, because the
/// question this answers is "how much" and an assertion cannot say that.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_alpha_strike_against_the_common_path_on_five_scenes() {
    let bytes = archive();
    let mut reached_anywhere = 0u64;
    let mut held_on_heat_anywhere = 0u64;
    let mut heat_closest_anywhere = 0.0f32;

    for scene in SCENES {
        let Some((off, pilots)) = run_scene(&bytes, scene, false) else {
            println!("\n{scene}: does not assemble");
            continue;
        };
        let (on, _) = run_scene(&bytes, scene, true).expect("it assembled a moment ago");
        reached_anywhere += on.alpha_strikes;
        held_on_heat_anywhere += on.heat_holds;
        heat_closest_anywhere = heat_closest_anywhere.max(on.heat_closest);

        let mode_pilots = pilots.iter().filter(|(_, mode)| *mode != 0).count();
        println!(
            "\n=== {scene}: {} actors, {mode_pilots} of them on a mode-1 or mode-2 pilot record",
            pilots.len()
        );
        println!("    pilots (record, mode): {pilots:?}");
        if on.alpha_strikes == 0 {
            // **Two different silences, and the report used to print one line
            // for both.** A scene with no `mode`-1 or `mode`-2 pilot cannot
            // reach the routine at all and is measuring nothing by
            // construction. A scene that places five of them and still runs it
            // zero times is measuring nothing for a *reason*, and the reason is
            // a property of that scene's engagement rather than of this code —
            // the alpha strike is reached only through `pursuit_target`, so an
            // actor that never closes never asks. `lut4scn1` is the second kind
            // and read as the first for as long as the two shared a line.
            if mode_pilots == 0 {
                println!(
                    "    no actor here is on a pilot record that selects it, so the two runs are the same code"
                );
            } else {
                println!(
                    "    {mode_pilots} actors would select it and not one ever did: the routine is reached only through `pursuit_target`, so nobody here closed to a firing opportunity in {TICKS} ticks"
                );
            }
            continue;
        }

        println!(
            "    the decision, per opportunity — this is the half that does not depend on the fight:"
        );
        println!(
            "      opportunities   common {:>7}   alpha {:>7}",
            off.selections, on.selections
        );
        println!(
            "      shot withheld   common {:>6.1}%   alpha {:>6.1}%",
            per_cent(off.holds, off.selections),
            per_cent(on.holds, on.selections)
        );
        println!(
            "      in band across them {} slots, {:.2} a selection",
            on.in_band,
            if on.alpha_strikes > 0 {
                on.in_band as f64 / on.alpha_strikes as f64
            } else {
                0.0
            }
        );
        println!(
            "      the heat budget's closest approach {:.0}% of the pilot's tolerance",
            on.heat_closest * 100.0
        );
        println!(
            "      of the alpha strikes, {:.1}% were abandoned on the heat budget ({} of {})",
            per_cent(on.heat_holds, on.alpha_strikes),
            on.heat_holds,
            on.alpha_strikes
        );
        println!(
            "      it marked a set on {:.1}% of them, averaging {:.2} weapons",
            per_cent(on.alpha_fired, on.alpha_strikes),
            if on.alpha_fired == 0 {
                0.0
            } else {
                on.marked as f64 / on.alpha_fired as f64
            }
        );

        println!(
            "    the fight, one sample each — the stream re-phases, so read the size and not the digits:"
        );
        println!(
            "      AI shots        common {:>7}   alpha {:>7}",
            off.ai_fired, on.ai_fired
        );
        println!(
            "      shots per opportunity common {:>8.3}   alpha {:>8.3}",
            off.ai_fired as f64 / off.selections.max(1) as f64,
            on.ai_fired as f64 / on.selections.max(1) as f64
        );
        println!(
            "      damage to the player  common {:>8.1}   alpha {:>8.1}",
            off.player_lost, on.player_lost
        );
        println!(
            "      actors destroyed      common {:>8}   alpha {:>8}",
            off.actors_destroyed, on.actors_destroyed
        );
        println!(
            "      peak AI heat          common {:>8.1}   alpha {:>8.1}",
            off.peak_ai_heat, on.peak_ai_heat
        );
    }

    assert!(
        reached_anywhere > 0,
        "the alpha strike was not reached on any of the five scenes, so this measured nothing"
    );
    // **The heat budget does not bite on shipped data, and this no longer
    // asserts that it does.**
    //
    // It used to, and the assertion was optimistic rather than wrong-headed:
    // the accumulated budget is the one rule that separates the alpha strike
    // from the common path, so a comparison in which it never fires is a
    // comparison of two paths that agreed. But it has never fired, on any
    // scene, across some fourteen hundred selections, and the measurement now
    // in the report says why rather than leaving it to be guessed:
    //
    // - a `mode`-2 pilot's tolerance is `trunc(75% x 65)` = **48**;
    // - the hottest an AI actor ever got across the five scenes is **28.5**;
    // - the alpha strike's own band filter leaves a pool of one or two weapons,
    //   so an accumulated volley adds single figures to that.
    //
    // The budget would need a volley of some twenty heat on top of an actor
    // already near its peak. Nothing on these five scenes comes close, and
    // `heat_closest` is what says how close — it is printed per scene above.
    //
    // So what is asserted instead is the pair that is actually load-bearing:
    // the routine is **reached**, and its heat term is **live** — the budget
    // was evaluated against a real tolerance rather than against a zero that
    // would make the rule vacuous. A run where `heat_closest` fell to zero
    // while alpha strikes still happened would mean the tolerance stopped
    // resolving, which is the failure this replaces.
    assert!(
        heat_closest_anywhere > 0.0,
        "alpha strikes ran and the heat budget was never evaluated against a \
         live tolerance, so the rule that separates the two paths is not wired \
         to anything"
    );
    println!(
        "\nthe heat budget's closest approach across all five scenes: {:.0}% of tolerance, \
         and it bit {held_on_heat_anywhere} times",
        heat_closest_anywhere * 100.0
    );
}
