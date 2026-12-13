//! What a mission says as it is carried out, and whether it ends when it is.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration mission_instruction:: -- --ignored --nocapture
//! ```
//!
//! Two questions from the third campaign flight, neither of which had an
//! instrument. The owner flew the training contract and reported that the
//! instructor said nothing and that a finished mission locked up; the first
//! is a question about the mission tables' sounds and the second about
//! whether the objective path reaches [`MissionRuntime::mission_over`] at
//! all. Both are answerable without a pilot, because a navigation
//! objective asks only where the asking group's anchor is: put the player
//! on the marker and the objective completes exactly as it would if he had
//! walked there.
//!
//! So this walks the training scene from marker to marker and prints what
//! the mission says at each step — the bar's lines, the voice channel's
//! and the sound each objective selects — and asserts that the star
//! resolves and that the ending sequencer runs afterwards.

use crate::common::archive_if_set;
use mercs_assets::groups;
use mercs_assets::mission_runtime;
use mercs_sim::ai::TargetFamily;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

/// The scene the campaign's first contract launches.
const SCENE: &str = "tra1scn1";

/// How many steps one objective is given before the walk gives up on it.
///
/// Generous: a record with a deadline of its own has to be allowed to reach
/// it, and the ending sequencer's own two seconds are 363 steps.
const STEPS_PER_OBJECTIVE: i32 = 4_000;

fn stand_in_catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        muzzle_height: 1_000.0,
        spawn_fall_is_harmless: true,
        convergence: mercs_sim::convergence::Convergence::Converged,
        ..crate::common::stand_ins()
    }
}

/// Assemble one named scene the way the client does.
fn build(bytes: &[u8], scene: &str) -> MissionRuntime {
    let resources = mission_runtime::bwd_resources(bytes);
    let closure = mission_runtime::closure_of(&resources, scene);
    assert!(!closure.is_empty(), "{scene} has no closure in the archive");
    let assembly = groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        mission_runtime::assemble(bytes, &closure, &assembly, &stand_in_catalog, stand_ins())
            .expect("a spawn should name a buildable Mech");
    mercs_app::geometry::measure_actors(bytes, &mut runtime, &report);
    let world = mercs_app::world::assemble(bytes, &closure);
    world.install(&mut runtime, &report.statics);
    runtime
}

/// **The training contract's own instruction, as the archive holds it.**
///
/// The mission tables name a sound beside each objective and beside each
/// group, and the materialiser resolves the **name** against the `SNDS`
/// group while the identifier stored beside it is dead
/// (`docs/formats/bwd-mtbl.md`). A name that matches no symbol resolves to
/// `-1` and plays nothing — and that is what the training instructor's
/// lines are. This prints the census so the negative is a measurement
/// rather than a guess.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_training_mission_names_the_sounds_it_has() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let runtime = build(&bytes, SCENE);
    let star = runtime.mission.player_star().expect("a player star");
    println!(
        "{SCENE}: player group {}, star {star} of {}",
        runtime.pilots[0].group,
        runtime.mission.spec.stars.len()
    );
    println!(
        "group sounds: success {:?}, failure {:?}",
        runtime.star_sounds.get(star).map(|pair| pair.0),
        runtime.star_sounds.get(star).map(|pair| pair.1)
    );
    let sounds = runtime
        .objective_sounds
        .get(star)
        .cloned()
        .unwrap_or_default();
    let mut named = 0;
    for (index, (success, failure)) in sounds.iter().enumerate() {
        let kind = runtime
            .kinds
            .get(star)
            .and_then(|k| k.get(index))
            .copied()
            .unwrap_or(0);
        let bound = runtime
            .bound
            .get(star)
            .and_then(|b| b.get(index))
            .map_or(0, mercs_sim::targets::BoundTargets::len);
        if *success > 0 || *failure > 0 {
            named += 1;
        }
        println!(
            "  objective {index:>2}: kind {kind:#x}, {bound} bound, success {success}, failure {failure}"
        );
    }
    println!(
        "{SCENE}: {named} of {} objectives select a sound",
        sounds.len()
    );
    assert!(
        !sounds.is_empty(),
        "the assembler carried no objective sounds at all"
    );
}

/// **The mission carried out, and the mission ending.**
///
/// The walk puts the player on each pending navigation objective's marker
/// in turn — which is the whole of what a `0x100` record asks — and steps
/// until the objective completes. What it reports is every line the mission
/// produced on the way; what it asserts is that the player's star resolves
/// and that [`MissionRuntime::mission_over`] follows, because the client
/// leaves a campaign mission on that and on nothing else.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_training_mission_can_be_completed_and_then_ends() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let mut runtime = build(&bytes, SCENE);
    let star = runtime.mission.player_star().expect("a player star");
    let input = MechInput::default();

    let mut spoken = Vec::new();
    let mut steps = 0i32;
    let mut visited = 0;
    loop {
        // The first pending objective of the player's star that binds a
        // navigation marker, which is the only kind this walk can carry out.
        let pending = (0..runtime.mission.objectives[star].len()).find(|index| {
            !runtime.mission.objectives[star][*index]
                .status
                .is_terminal()
                && runtime
                    .bound
                    .get(star)
                    .and_then(|b| b.get(*index))
                    .is_some_and(|bound| {
                        bound
                            .handles()
                            .iter()
                            .any(|h| h.family() == Some(TargetFamily::NavigationMarker))
                    })
        });
        let Some(index) = pending else { break };
        let marker = runtime.bound[star][index]
            .handles()
            .iter()
            .copied()
            .find(|h| h.family() == Some(TargetFamily::NavigationMarker))
            .and_then(|h| runtime.world.position(h));
        let Some(marker) = marker else {
            panic!("objective {index} binds a marker the world does not hold");
        };
        let anchor = runtime.observers[star].anchor;
        println!(
            "walking to objective {index} at ({:.0}, {:.0}, {:.0}); anchor {:?} at {:?}, radius {:?}",
            marker.x,
            marker.y,
            marker.z,
            anchor,
            anchor
                .and_then(|h| runtime.world.position(h))
                .map(|p| (p.x, p.y, p.z)),
            runtime.bound[star][index]
                .handles()
                .iter()
                .copied()
                .find(|h| h.family() == Some(TargetFamily::NavigationMarker))
                .and_then(|h| runtime.world.marker_radius(h)),
        );
        runtime.pilots[0].mech.position = marker;
        let before = runtime.mission.objectives[star][index].status;
        let mut spent = 0;
        while runtime.mission.objectives[star][index].status == before
            && spent < STEPS_PER_OBJECTIVE
        {
            // Held on the marker: the physical update moves a Mech even at
            // rest, and one step of drift is enough to leave a tight radius.
            runtime.pilots[0].mech.position = marker;
            runtime.step(&input);
            spoken.append(&mut runtime.spoken);
            spent += 1;
            steps += 1;
        }
        println!(
            "  objective {index} is {:?} after {spent} steps; {} lines spoken so far",
            runtime.mission.objectives[star][index].status,
            spoken.len()
        );
        println!(
            "  statuses {:?}",
            runtime.mission.objectives[star]
                .iter()
                .enumerate()
                .map(|(i, o)| format!(
                    "{i}:{:?}{}",
                    o.status,
                    if o.activated_seconds.is_some() {
                        "*"
                    } else {
                        ""
                    }
                ))
                .collect::<Vec<_>>()
        );
        assert!(
            spent < STEPS_PER_OBJECTIVE,
            "objective {index} never completed with the player standing on its marker"
        );
        visited += 1;
        if runtime.mission.complete() {
            break;
        }
    }

    println!(
        "{SCENE}: {visited} navigation objectives carried out in {steps} steps; star {:?}, outcome {:?}",
        runtime.mission.stars[star].status,
        runtime.mission.outcome()
    );
    for line in &spoken {
        println!("  spoke SNDS {} (tail {:?})", line.head, line.tail);
    }
    assert!(
        runtime.mission.complete(),
        "the player's star never resolved"
    );

    // **And the ending runs.** This is the half the third flight reported:
    // the client leaves a campaign mission when the runtime says the mission
    // is over, and nothing else in it ever ends one.
    assert!(
        !runtime.mission_over(),
        "the sequencer's two seconds have not run yet"
    );
    let latched_at = runtime.tick;
    let mut tail = 0;
    while !runtime.mission_over() {
        runtime.step(&input);
        spoken.append(&mut runtime.spoken);
        tail += 1;
        assert!(tail < 1_000, "the ending sequencer never finished");
    }
    println!(
        "{SCENE}: the mission was over {} ticks after the star resolved, {} lines in all",
        runtime.tick - latched_at,
        spoken.len()
    );
    assert_eq!(
        runtime.tick - latched_at,
        mercs_sim::mission_end::ENDING_TICKS + 1
    );
}

/// **How much of the archive's instruction is loose**, over every mission.
///
/// The corpus in `docs/formats/bwd-mtbl.md` counted 648 of 3,231 objective
/// records naming a success sound and read the rest as selecting none. That
/// count is the *archive's* half. This runs the same walk over both
/// namespaces and reports what the loose `keating` directory adds, which is
/// the measurement the correction rests on.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_mission_tables_name_sounds_in_both_namespaces() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let loose = mercs_assets::loose_sounds::registry();
    println!(
        "loose sounds: {} files under {}",
        loose.len(),
        mercs_assets::loose_sounds::SOUND_DIRECTORY
    );
    let resources = mission_runtime::bwd_resources(&bytes);
    let scenes: Vec<String> = mission_runtime::mission_scenes(&resources);
    let mut records = 0usize;
    let mut from_archive = 0usize;
    let mut from_loose = 0usize;
    let mut unresolved = 0usize;
    let mut scenes_with_loose = 0usize;
    for scene in &scenes {
        let closure = mission_runtime::closure_of(&resources, scene);
        let assembly = groups::assemble(&closure, |_| None);
        let Some((runtime, _)) =
            mission_runtime::assemble(&bytes, &closure, &assembly, &stand_in_catalog, stand_ins())
        else {
            continue;
        };
        let mut here = 0usize;
        for star in &runtime.objective_sounds {
            for (success, failure) in star {
                records += 1;
                for id in [*success, *failure] {
                    if id <= 0 {
                        unresolved += 1;
                    } else if mercs_assets::loose_sounds::is_loose(id) {
                        from_loose += 1;
                        here += 1;
                    } else {
                        from_archive += 1;
                    }
                }
            }
        }
        if here > 0 {
            scenes_with_loose += 1;
            println!("  {scene}: {here} loose lines");
        }
    }
    println!(
        "{} scenes, {records} objective records: {from_archive} archive sounds, {from_loose} loose, {unresolved} none; {scenes_with_loose} scenes name a loose file",
        scenes.len()
    );
    assert!(
        loose.is_empty() || from_loose > 0,
        "the loose directory is populated and no mission table reaches it"
    );
}
