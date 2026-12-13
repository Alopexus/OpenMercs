//! **A disable objective granted on a lost leg** (wave 5, A8; the owner,
//! 2026-10-16: "let's add an enhanced rule to grant it as soon as the rogue
//! loses a leg").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration disable_on_leg:: -- --ignored --nocapture --test-threads=1
//! ```
//!
//! rog1scn1's "Disable Rogue Mech" (group 0 record 6) asks nothing of the
//! world: it is a placeholder its controls resolve, granted when the living
//! rogue (group 1's `rog1ens1`, "Rogue Thug") misses one of its waypoint
//! legs' deadlines and failed when the rogue is destroyed
//! (`mercs_sim::disable_on_leg`). The census finds every scene carrying a
//! disable objective of that shape; the flights show the rule against the
//! original's on rog1scn1, with everything else held still.

use crate::common::{archive, stand_ins};
use mercs_assets::mission_runtime as assembly;
use mercs_sim::damage::BodyLocation;
use mercs_sim::disable_on_leg::{DisableOnLeg, disable_objectives, targets};
use mercs_sim::mech::MechInput;
use mercs_sim::mission::{Reference, Relation, Status, kind, mission_seconds};
use mercs_sim::mission_runtime::MissionRuntime;

/// `scene` assembled, its world installed, and the scene's labels.
fn assembled(bytes: &[u8], scene: &str) -> (MissionRuntime, assembly::AssemblyReport) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .unwrap_or_else(|| panic!("{scene} assembles"));
    mercs_app::world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    (runtime, report)
}

fn reference_text(r: Reference) -> String {
    format!("({},{})", r.group, r.record)
}

/// **The census**: every record of the 108 mission scenes that a
/// `0x100000` control grants on another group's failed record, whether it
/// has the exact shape ([`disable_objectives`]), and for each exact match
/// its target. Asserts that rog1scn1's record 6 is a match, that every
/// match's target is one actor of its route group, and lists the rest.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_disable_objective_of_the_shipped_scenes() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let mut matches = Vec::new();
    let mut near = 0;
    let mut placeholders = 0;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let tables = assembly::mission_tables(&closure);
        let (runtime, report) = assembled(&bytes, scene);
        let spec = &runtime.mission.spec;
        let description = |r: Reference| {
            tables
                .iter()
                .find(|t| t.group_index == i32::from(r.group))
                .and_then(|t| t.records.get(usize::from(r.record)))
                .map_or(String::new(), |o| o.description.trim().to_owned())
        };
        for star in &spec.stars {
            for (index, objective) in star.objectives.iter().enumerate() {
                let own = Reference {
                    group: star.group_index as u8,
                    record: index as u8,
                };
                if mercs_sim::disable_on_leg::is_placeholder(objective, own) {
                    placeholders += 1;
                }
            }
        }
        let shapes = disable_objectives(spec);
        // Near: granted by a control on another group's failed record.
        let mut granted_on_failure = Vec::new();
        for star in &spec.stars {
            for objective in &star.objectives {
                if objective.kind_mask & kind::CONTROL_OBJECTIVE_SUCCEEDS == 0 {
                    continue;
                }
                let Some(target) = objective.control_target else {
                    continue;
                };
                if objective
                    .dependencies
                    .iter()
                    .any(|d| d.relation == Relation::Failed && d.reference.group != target.group)
                    && !granted_on_failure.contains(&target)
                {
                    granted_on_failure.push(target);
                }
            }
        }
        for target in granted_on_failure {
            let exact = shapes.iter().find(|s| s.disable == target);
            let Some(shape) = exact else {
                near += 1;
                let record = spec
                    .stars
                    .iter()
                    .find(|s| s.group_index == i32::from(target.group))
                    .and_then(|s| s.objectives.get(usize::from(target.record)));
                println!(
                    "near   {scene:<9} {} {:?}: kind {:#x}, deps {:?}",
                    reference_text(target),
                    description(target),
                    record.map_or(0, |r| r.kind_mask),
                    record.map(|r| &r.dependencies)
                );
                continue;
            };
            let actors = targets(&runtime, shape);
            let labels: Vec<String> = actors
                .iter()
                .map(|index| {
                    let actor = runtime.ai[*index].actor_index;
                    format!(
                        "ai {index} group {} {:?} {:?} ({})",
                        runtime.ai[*index].group,
                        report.actor_labels.get(actor).cloned().unwrap_or_default(),
                        report.actor_pilots.get(actor).cloned().unwrap_or_default(),
                        report.actor_chassis.get(actor).cloned().unwrap_or_default(),
                    )
                })
                .collect();
            let legs: Vec<String> = shape
                .legs
                .iter()
                .map(|leg| {
                    let deadline = mercs_sim::disable_on_leg::locate(spec, *leg)
                        .map_or(0, |(s, i)| spec.stars[s].objectives[i].deadline_seconds);
                    format!("{} {deadline} s", reference_text(*leg))
                })
                .collect();
            println!(
                "exact  {scene:<9} {} {:?} (player group {}): route group {}, granted by {:?}, legs [{}], failed by {:?} on destroy {:?}; target {}",
                reference_text(shape.disable),
                description(shape.disable),
                runtime.pilots[0].group,
                shape.route_group,
                shape
                    .granted_by
                    .iter()
                    .map(|r| reference_text(*r))
                    .collect::<Vec<_>>(),
                legs.join(", "),
                shape
                    .failed_by
                    .iter()
                    .map(|r| reference_text(*r))
                    .collect::<Vec<_>>(),
                shape
                    .destroy
                    .iter()
                    .map(|r| reference_text(*r))
                    .collect::<Vec<_>>(),
                labels.join("; ")
            );
            assert_eq!(actors.len(), 1, "{scene}: one target actor");
            matches.push((scene.clone(), shape.disable));
        }
        // An exact shape not found by the near scan would be a bug in one of
        // the two.
        for shape in &shapes {
            assert!(
                matches.contains(&(scene.clone(), shape.disable)),
                "{scene}: {} exact but not near",
                reference_text(shape.disable)
            );
        }
    }
    println!(
        "{} scenes; {placeholders} placeholder records; {} granted on another group's failure: {} exact, {near} not",
        scenes.len(),
        matches.len() + near,
        matches.len()
    );
    assert_eq!(scenes.len(), 108, "every mission scene");
    assert!(
        matches.contains(&(
            "rog1scn1".to_owned(),
            Reference {
                group: 0,
                record: 6
            }
        )),
        "rog1scn1's Disable Rogue Mech"
    );
}

/// **The census from the tables alone**, for an archive this project cannot
/// assemble a flight from (the 8-bit build's, `MERCS_PRJ` pointed at it):
/// every scene's exact shapes, from its `MTBL` records as the runtime builds
/// its specification. No targets: those need the world.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_disable_objective_by_its_tables() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let mut matches = Vec::new();
    for scene in &scenes {
        let tables = assembly::mission_tables(&assembly::closure_of(&resources, scene));
        let (spec, _) = mercs_assets::mission::mission_from_tables(&tables);
        for shape in disable_objectives(&spec) {
            println!(
                "exact  {scene:<9} {} route group {}, granted by {} controls on {} legs, failed by {:?} on destroy {:?}",
                reference_text(shape.disable),
                shape.route_group,
                shape.granted_by.len(),
                shape.legs.len(),
                shape
                    .failed_by
                    .iter()
                    .map(|r| reference_text(*r))
                    .collect::<Vec<_>>(),
                shape
                    .destroy
                    .iter()
                    .map(|r| reference_text(*r))
                    .collect::<Vec<_>>(),
            );
            matches.push((scene.clone(), shape.disable));
        }
    }
    println!("{} scenes; {} exact", scenes.len(), matches.len());
    assert_eq!(
        matches,
        vec![(
            "rog1scn1".to_owned(),
            Reference {
                group: 0,
                record: 6
            }
        )],
        "rog1scn1's Disable Rogue Mech, alone"
    );
}

const LEFT_LEG: usize = BodyLocation::LeftLeg as usize;
const CENTRE_TORSO: usize = BodyLocation::CenterTorso as usize;

/// The player's objectives as the mission menu lists them
/// (`mercs_app::hud::objectives_text`), one string a line.
fn objectives(
    runtime: &MissionRuntime,
    tables: &[mercs_formats::mtbl::MissionTable],
) -> Vec<String> {
    let text = mercs_app::hud::objectives_text(&runtime.mission, runtime.tick, tables);
    text.lines
        .iter()
        .take(usize::from(text.count))
        .map(|line| {
            let end = line.iter().position(|b| *b == 0).unwrap_or(line.len());
            String::from_utf8_lossy(&line[..end]).into_owned()
        })
        .collect()
}

/// rog1scn1's mission tables, for the objectives' text.
fn rog1_tables(bytes: &[u8]) -> Vec<mercs_formats::mtbl::MissionTable> {
    let resources = assembly::bwd_resources(bytes);
    assembly::mission_tables(&assembly::closure_of(&resources, "rog1scn1"))
}

/// rog1scn1 under `rule`, with the rogue's index.
fn rog1(bytes: &[u8], rule: DisableOnLeg) -> (MissionRuntime, usize) {
    let (mut runtime, _) = assembled(bytes, "rog1scn1");
    runtime.disable_on_leg = rule;
    let shapes = disable_objectives(&runtime.mission.spec);
    assert_eq!(shapes.len(), 1, "rog1scn1 carries one disable objective");
    let rogue = targets(&runtime, &shapes[0]);
    assert_eq!(rogue.len(), 1, "one rogue");
    (runtime, rogue[0])
}

fn status(runtime: &MissionRuntime, group: u8, record: usize) -> (Status, Option<i32>) {
    let star = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == i32::from(group))
        .expect("the group");
    let state = runtime.mission.objectives[star][record];
    (state.status, state.completed_seconds)
}

fn activated(runtime: &MissionRuntime, group: u8, record: usize) -> Option<i32> {
    let star = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == i32::from(group))
        .expect("the group");
    runtime.mission.objectives[star][record].activated_seconds
}

/// Step until `done` or `ticks` more ticks, returning the tick it held at.
fn step_until(
    runtime: &mut MissionRuntime,
    ticks: i32,
    mut done: impl FnMut(&MissionRuntime) -> bool,
) -> Option<i32> {
    for _ in 0..ticks {
        runtime.step(&MechInput::default());
        if done(runtime) {
            return Some(runtime.tick);
        }
    }
    None
}

/// The rogue's first route leg (group 1 record 1) active, from the 120 s
/// timer, with the rogue walking it.
fn to_the_first_leg(runtime: &mut MissionRuntime) -> i32 {
    step_until(runtime, 125 * 181, |r| activated(r, 1, 1).is_some())
        .expect("the first leg activates by the 120 s timer")
}

/// Empty a section's structure, as a hit that breaches it would, for the
/// step's settle to run its handler.
fn empty(runtime: &mut MissionRuntime, actor: usize, section: usize) {
    runtime.ai[actor].mech.sections[section].internal = 0.0;
}

/// **The rogue legged during an active leg**: under Enhanced's rule record 6
/// is granted on the tick the leg comes off; under the original's only when
/// that leg's deadline runs out, as its control does. The held first stage
/// (drive 0.2) grants nothing under either. Everything else is held still:
/// the same scene, stand-ins and inputs.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_legged_rogue_is_disabled_at_once_under_enhanced_and_at_the_deadline_under_classic() {
    let bytes = archive();
    let tables = rog1_tables(&bytes);
    for rule in [DisableOnLeg::LegLost, DisableOnLeg::Deadline] {
        let (mut runtime, rogue) = rog1(&bytes, rule);
        let active = to_the_first_leg(&mut runtime);
        let started = activated(&runtime, 1, 1).expect("active");
        // Into the leg, then the first emptying: held at drive 0.2.
        step_until(&mut runtime, 10 * 181, |_| false);
        empty(&mut runtime, rogue, LEFT_LEG);
        runtime.step(&MechInput::default());
        let mech = &runtime.ai[rogue].mech;
        assert!(mech.hobbled[LEFT_LEG], "{rule:?}: the first stage holds");
        assert!((mech.impairment - 0.2).abs() < 1e-6);
        step_until(&mut runtime, 181, |_| false);
        assert_eq!(
            status(&runtime, 0, 6).0,
            Status::Pending,
            "{rule:?}: a held leg grants nothing"
        );
        // The second emptying throws it: drive 0, the topple.
        empty(&mut runtime, rogue, LEFT_LEG);
        runtime.step(&MechInput::default());
        let legged = runtime.tick;
        let mech = &runtime.ai[rogue].mech;
        assert!(mech.destroyed_marks[LEFT_LEG], "{rule:?}: the leg is lost");
        assert_eq!(mech.impairment, 0.0);
        assert!(!mech.destroyed, "{rule:?}: the rogue lives");
        let after = status(&runtime, 0, 6);
        let disable_line = |runtime: &MissionRuntime| {
            objectives(runtime, &tables)
                .into_iter()
                .find(|line| line.starts_with("Disable"))
                .unwrap_or_default()
        };
        println!(
            "{rule:?}: the objectives on the tick the leg came off: {:?}",
            objectives(&runtime, &tables)
        );
        let line_at_leg = disable_line(&runtime);
        let resolved = step_until(&mut runtime, 100 * 181, |r| {
            status(r, 0, 6).0 != Status::Pending
        })
        .unwrap_or(runtime.tick);
        let (final_status, completed) = status(&runtime, 0, 6);
        let leg_one = status(&runtime, 1, 1);
        println!(
            "{rule:?}: leg 1 active at tick {active} (second {started}); legged at tick {legged} (second {}); record 6 {after:?} on that tick, {final_status:?} at second {completed:?} (tick {resolved}); leg 1 {leg_one:?}",
            mission_seconds(legged)
        );
        assert_eq!(final_status, Status::Succeeded, "{rule:?}");
        assert_eq!(disable_line(&runtime), "Disable Rogue Mech: Complete");
        match rule {
            DisableOnLeg::LegLost => {
                assert_eq!(
                    after,
                    (Status::Succeeded, Some(mission_seconds(legged))),
                    "granted on the tick the leg came off"
                );
                assert_eq!(line_at_leg, "Disable Rogue Mech: Complete");
                // Record 22 failed the rogue's last leg in the same pass.
                assert_eq!(status(&runtime, 1, 5).0, Status::Failed, "record 22");
            }
            DisableOnLeg::Deadline => {
                assert_eq!(after.0, Status::Pending, "nothing when the leg comes off");
                assert_eq!(line_at_leg, "Disable Rogue Mech: Not started");
                // The first leg's 90 s, strictly: expired at 91 s elapsed.
                assert_eq!(leg_one, (Status::TimedOut, Some(started + 91)));
                assert_eq!(completed, Some(started + 91), "at the leg's deadline");
            }
        }
    }
}

/// **An untouched rogue is never disabled by the rule**: under Enhanced's
/// rule, with nothing struck, record 6 stays pending while the rogue walks
/// its first leg, and that leg is reached in time (so the route is walkable
/// in this build: the research note's negative control).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_untouched_rogue_is_never_disabled_by_the_rule() {
    let bytes = archive();
    let (mut runtime, rogue) = rog1(&bytes, DisableOnLeg::LegLost);
    to_the_first_leg(&mut runtime);
    let started = activated(&runtime, 1, 1).expect("active");
    let resolved = step_until(&mut runtime, 92 * 181, |r| status(r, 1, 1).0.is_terminal());
    let leg_one = status(&runtime, 1, 1);
    println!(
        "untouched: leg 1 from second {started}, {leg_one:?} at tick {resolved:?}; record 6 {:?}; rogue marks {:?}",
        status(&runtime, 0, 6),
        runtime.ai[rogue].mech.destroyed_marks
    );
    assert_eq!(
        leg_one.0,
        Status::Succeeded,
        "the first leg is reached in time"
    );
    assert_eq!(status(&runtime, 0, 6).0, Status::Pending, "never granted");
    assert!(!runtime.ai[rogue].mech.destroyed_marks.iter().any(|m| *m));
}

/// **A destroyed rogue fails it**, under either rule, and the mission with
/// it (record 3). And a rogue legged and then destroyed: the objective
/// stays granted under Enhanced's rule (record 9 finds it resolved) while
/// record 3 still fails the player's group, as the original's group-fail
/// arm overwrites a resolved group.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_destroyed_rogue_fails_it_and_a_later_kill_still_fails_the_mission() {
    let bytes = archive();
    for rule in [DisableOnLeg::LegLost, DisableOnLeg::Deadline] {
        let (mut runtime, rogue) = rog1(&bytes, rule);
        to_the_first_leg(&mut runtime);
        empty(&mut runtime, rogue, CENTRE_TORSO);
        runtime.step(&MechInput::default());
        assert!(runtime.ai[rogue].mech.destroyed, "{rule:?}: the rogue dies");
        step_until(&mut runtime, 181, |_| false);
        let disable = status(&runtime, 0, 6).0;
        let star = runtime.mission.stars[0].status;
        println!("{rule:?}, destroyed: record 6 {disable:?}, the player's group {star:?}");
        assert_eq!(disable, Status::Failed, "{rule:?}: record 9");
        assert_eq!(star, Status::Failed, "{rule:?}: record 3");
    }
    let (mut runtime, rogue) = rog1(&bytes, DisableOnLeg::LegLost);
    to_the_first_leg(&mut runtime);
    for _ in 0..2 {
        empty(&mut runtime, rogue, LEFT_LEG);
        runtime.step(&MechInput::default());
    }
    assert_eq!(status(&runtime, 0, 6).0, Status::Succeeded, "granted");
    assert_eq!(runtime.mission.stars[0].status, Status::Active);
    step_until(&mut runtime, 5 * 181, |_| false);
    empty(&mut runtime, rogue, CENTRE_TORSO);
    runtime.step(&MechInput::default());
    step_until(&mut runtime, 181, |_| false);
    let disable = status(&runtime, 0, 6).0;
    let star = runtime.mission.stars[0].status;
    println!("legged, then destroyed: record 6 {disable:?}, the player's group {star:?}");
    assert_eq!(disable, Status::Succeeded, "stays granted");
    assert_eq!(star, Status::Failed, "record 3 fails the mission");
}
