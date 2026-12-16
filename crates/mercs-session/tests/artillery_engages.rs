//! **Crystal Storm's artillery shells the assault lance once it is found**
//! (`RULE` 141, ADR 0281; the tester batch's item 27: "the artillery pieces
//! often delay engaging the assault lance after the player has found it, or
//! fire at a thin rate").
//!
//! `mcc3scn1` flown under each preset with the player standing until 10 s,
//! then put 350 m west of the lance's marker, which succeeds his objective 2
//! (reach within 400 m) and activates the artillery group's destroy order.
//! From the find, each of the three `turreti` on the butte must open its
//! first cycle within [`FIRST_SHELL_BOUND`] and the three together open at
//! least [`MINUTE_FLOOR`] in the following minute. The control is the rule
//! before, a Custom ruleset with `TargetAim::Legs`: a gun in `target` whose
//! torso is never asked for the pan waits for the lance to walk into ten
//! degrees of its hull, so at least one gun's first shell comes later than
//! [`CONTROL_LATE`] (or never), which proves the place reproduces the fault.
//!
//! Archive test: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test artillery_engages -- --ignored --nocapture
//! ```

use mercs_campaign::ruleset::{Rules, Ruleset, TargetAim};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission::Status;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::SlotPhase;

/// Ticks a second.
const SECOND: i32 = 181;
/// The second the player is put at the lance.
const PUT_AT: i32 = 10;
/// Where he is put: 350 m west of the lance's marker at `(27000, -105000)`.
const PLACE: (f32, f32) = (-8_000.0, -105_000.0);
/// Each gun's first cycle comes within this of the find.
const FIRST_SHELL_BOUND: i32 = 10 * SECOND;
/// The three guns open at least this many cycles in the minute after it.
const MINUTE_FLOOR: u32 = 12;
/// Under the rule before, at least one gun's first cycle is later than this.
const CONTROL_LATE: i32 = 20 * SECOND;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `mcc3scn1` as a flight under `ruleset` starts it.
fn mission(bytes: &[u8], ruleset: Ruleset) -> MissionRuntime {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec!["mcc3scn1".to_owned()];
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
    runtime
}

/// What the guns did after the find: the find's tick, each gun's first
/// cycle (ticks after the find), and the cycles the three opened in the
/// minute after it.
struct Engagement {
    found: i32,
    first: Vec<Option<i32>>,
    minute: u32,
}

fn fly(bytes: &[u8], ruleset: Ruleset) -> Engagement {
    let mut runtime = mission(bytes, ruleset);
    let guns: Vec<usize> = (0..runtime.ai.len())
        .filter(|&i| runtime.ai[i].mech.is_emplacement())
        .collect();
    assert_eq!(guns.len(), 3, "mcc3scn1 places three artillery pieces");
    let idle = MechInput::default();
    let mut found = None;
    let mut first = vec![None; guns.len()];
    let mut minute = 0;
    let mut was: Vec<Vec<bool>> = guns
        .iter()
        .map(|&i| vec![false; runtime.ai[i].mech.slots.len()])
        .collect();
    while runtime.tick < (PUT_AT + 75) * SECOND {
        let _ = runtime.step(&idle);
        let tick = runtime.tick;
        if tick == PUT_AT * SECOND {
            let (x, z) = PLACE;
            let y = runtime.support.landing_ground(x, z, 1.0e6);
            runtime.pilots[0].mech.position = Vector3 { x, y, z };
            runtime.pilots[0].previous_position = runtime.pilots[0].mech.position;
        }
        if found.is_none() && runtime.mission.objectives[0][2].status == Status::Succeeded {
            assert!(tick >= PUT_AT * SECOND, "the find is the player's own");
            found = Some(tick);
        }
        for (g, &i) in guns.iter().enumerate() {
            for (k, slot) in runtime.ai[i].mech.slots.iter().enumerate() {
                let firing = slot.phase == SlotPhase::Firing;
                if firing
                    && !was[g][k]
                    && let Some(at) = found
                {
                    first[g].get_or_insert(tick - at);
                    if tick - at < 60 * SECOND {
                        minute += 1;
                    }
                }
                was[g][k] = firing;
            }
        }
    }
    Engagement {
        found: found.expect("the player's objective 2 succeeds where he is put"),
        first,
        minute,
    }
}

fn report(label: &str, e: &Engagement) {
    let firsts: Vec<String> = e
        .first
        .iter()
        .map(|f| f.map_or("none".to_owned(), |t| format!("{:.1} s", t as f32 / 181.0)))
        .collect();
    println!(
        "{label}: the find at {:.1} s; first cycles after it [{}]; the minute after: {} cycles",
        e.found as f32 / 181.0,
        firsts.join(", "),
        e.minute
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn crystal_storms_artillery_shells_the_lance_once_it_is_found() {
    let bytes = archive();
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        assert_eq!(
            ruleset.rules.target_aim,
            TargetAim::Torso,
            "{label}'s column"
        );
        let e = fly(&bytes, ruleset);
        report(label, &e);
        for (g, f) in e.first.iter().enumerate() {
            assert!(
                f.is_some_and(|t| t <= FIRST_SHELL_BOUND),
                "{label}: gun {g}'s first cycle {f:?} ticks after the find, bound {FIRST_SHELL_BOUND}"
            );
        }
        assert!(
            e.minute >= MINUTE_FLOOR,
            "{label}: {} cycles in the minute after the find, floor {MINUTE_FLOOR}",
            e.minute
        );
    }
    // The control: the rule before, a Custom ruleset.
    let legs = Ruleset {
        rules: Rules {
            target_aim: TargetAim::Legs,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    };
    let e = fly(&bytes, legs);
    report("Enhanced with the legs (the rule before)", &e);
    assert!(
        e.first.iter().any(|f| f.is_none_or(|t| t > CONTROL_LATE)),
        "the control reproduces the late shell: {:?}",
        e.first
    );
}
