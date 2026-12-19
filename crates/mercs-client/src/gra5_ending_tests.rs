//! **gra5scn1 flown to its end** (a tester: the mission "is broken and
//! doesn't complete"). The scene built as the client builds a flight, in
//! both presets, and flown by a script that does what each shown record
//! asks: the player set on every place a record wants reached, and every
//! actor or object a record wants destroyed destroyed. Every record of
//! every group is traced as it moves, and every few seconds each record
//! still holding the player's star, with its bound targets' places and
//! states.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::ai::TargetFamily;
use mercs_sim::mission::{Requirement, Status, kind};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

const SCENE: &str = "gra5scn1";

fn archive() -> mercs_shell::Archive {
    mercs_shell::Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap()
}

/// The scene built as the client builds a flight, under `preset`.
fn build(bytes: &[u8], preset: mercs_campaign::ruleset::Ruleset) -> crate::Client {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let arguments = vec![SCENE.to_owned(), "--mech".to_owned(), "catapult".to_owned()];
    let sound = crate::audio::SoundHost::null(bytes);
    crate::campaign::pin_ruleset(Some(preset));
    let built = crate::build_mission(
        bytes,
        &path,
        &arguments,
        Some("catapult".to_owned()),
        None,
        sound,
    );
    crate::campaign::pin_ruleset(None);
    let mut built = built.expect("gra5scn1 builds");
    assert!(built.scene.eq_ignore_ascii_case(SCENE));
    built.client.flight_recording = None;
    built.client.flight_playback = None;
    built.client
}

fn family(runtime: &MissionRuntime, h: mercs_sim::ai::TargetHandle) -> &'static str {
    match h.family() {
        Some(TargetFamily::Actor) => "actor",
        Some(TargetFamily::StaticWorldObject) => "static",
        Some(TargetFamily::NavigationMarker) => {
            let _ = runtime;
            "marker"
        }
        None => "?",
    }
}

/// One bound target described: family, slot, place and state.
fn describe(runtime: &MissionRuntime, h: mercs_sim::ai::TargetHandle) -> String {
    let at = runtime
        .world
        .position(h)
        .map(|p| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z))
        .unwrap_or_else(|| "-".into());
    let flags = runtime.world.flags(h).map(|f| format!("{f:?}"));
    let mut extra = String::new();
    if h.family() == Some(TargetFamily::Actor) {
        let index = runtime.actor_handles.iter().position(|x| *x == Some(h));
        if let Some(index) = index {
            if let Some(ai) = runtime.ai.iter().find(|a| a.actor_index == index) {
                extra = format!(
                    " ai group {} state {} destroyed {} lifecycle {}",
                    ai.group, ai.rules.state, ai.mech.destroyed, ai.mech.power.state
                );
            } else {
                extra = format!(" actor index {index}, no AI");
            }
        }
    }
    format!(
        "{} {} at {at} flags {flags:?}{extra}",
        family(runtime, h),
        h.slot()
    )
}

/// What a record binds; nothing for a record appended after the bindings
/// (a closer).
fn bound_of(
    runtime: &MissionRuntime,
    star: usize,
    record: usize,
) -> Vec<mercs_sim::ai::TargetHandle> {
    runtime
        .bound
        .get(star)
        .and_then(|b| b.get(record))
        .map(|b| b.handles().to_vec())
        .unwrap_or_default()
}

/// Destroy what a record binds: an AI actor's centre torso emptied, a
/// static destroyed as a last hit destroys it.
fn destroy_bound(runtime: &mut MissionRuntime, star: usize, record: usize) {
    let handles: Vec<_> = bound_of(runtime, star, record);
    let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
    for slot in 0..runtime.ai.len() {
        let index = runtime.ai[slot].actor_index;
        let own = runtime.actor_handles.get(index).copied().flatten();
        if own.is_some_and(|h| handles.contains(&h)) {
            runtime.ai[slot].mech.sections[centre].internal = 0.0;
        }
    }
    for index in 0..runtime.scenery_statics.len() {
        if runtime.scenery_statics[index].is_some_and(|link| handles.contains(&link.handle)) {
            runtime.destroy_static_for_review(index);
        }
    }
}

fn set_player_at(runtime: &mut MissionRuntime, at: Vector3) {
    let y = runtime.support.height_below(at.x, at.z, at.y + 100_000.0);
    let p = Vector3 {
        x: at.x,
        y,
        z: at.z,
    };
    runtime.pilots[0].mech.position = p;
    runtime.pilots[0].mech.integrated_position = p;
    runtime.pilots[0].previous_position = p;
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
}

/// The table, every group.
fn print_table(label: &str, runtime: &MissionRuntime) {
    for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
        println!(
            "{label}: star {star} group {} deadline {} records {}",
            spec.group_index,
            spec.deadline_seconds,
            spec.objectives.len()
        );
        for (record, o) in spec.objectives.iter().enumerate() {
            let targets: Vec<String> = bound_of(runtime, star, record)
                .iter()
                .map(|h| describe(runtime, *h))
                .collect();
            println!(
                "{label}:   g{} r{record} kind {:#x} {:?} {} deps {:?} {:?} control {:?} deadline {} limit {} targets {targets:?}",
                spec.group_index,
                o.kind_mask,
                o.requirement,
                if o.visible { "shown" } else { "hidden" },
                o.dependency_mode,
                o.dependencies
                    .iter()
                    .map(|d| (d.relation, d.reference.group, d.reference.record))
                    .collect::<Vec<_>>(),
                o.control_target.map(|t| (t.group, t.record)),
                o.deadline_seconds,
                o.actor_limit,
            );
        }
    }
}

/// What a flight saw.
#[derive(Debug, Default)]
struct Seen {
    star_end: Option<(i32, Status)>,
    over_at: Option<i32>,
    reason: Option<String>,
}

/// What the script does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    /// Nothing: the player stands.
    Idle,
    /// What the briefing asks, every mandatory record shown carried out.
    Win,
    /// The protected object destroyed.
    Lose,
}

/// Fly `script` `ticks` ticks.
fn fly(label: &str, client: &mut crate::Client, ticks: i32, script: Script) -> Seen {
    let star = client
        .runtime
        .mission
        .player_star()
        .expect("a player's star");
    print_table(label, &client.runtime);
    let period: i32 = std::env::var("MERCS_GRA5_PERIOD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(905);
    let whole = client.runtime.pilots[0].mech.sections;
    let idle = ActionState::default();
    let mut statuses: Vec<Vec<Status>> = client
        .runtime
        .mission
        .objectives
        .iter()
        .map(|g| g.iter().map(|o| o.status).collect())
        .collect();
    let mut stars: Vec<Status> = client
        .runtime
        .mission
        .stars
        .iter()
        .map(|s| s.status)
        .collect();
    let mut destroyed = vec![false; statuses[star].len()];
    let mut seen = Seen::default();
    let start = client.runtime.tick;
    while client.runtime.tick - start < ticks {
        let tick = client.runtime.tick - start;
        if script != Script::Idle && tick > 400 && tick % 181 == 0 {
            let runtime = &mut client.runtime;
            let group = runtime.pilots[0].group;
            let spec = runtime.mission.spec.stars[star].objectives.clone();
            for (record, o) in spec.iter().enumerate() {
                let state = &runtime.mission.objectives[star][record];
                // What the briefing asks: the mandatory records shown.
                if state.status != Status::Active
                    || o.requirement != Requirement::Mandatory
                    || destroyed[record]
                {
                    continue;
                }
                let m = o.kind_mask;
                let handles: Vec<_> = bound_of(runtime, star, record);
                if script == Script::Lose {
                    // The protected object destroyed.
                    if m & kind::PROTECT_TARGETS != 0 {
                        println!("{label}: tick {tick:>6} script: destroying r{record}'s targets");
                        destroy_bound(runtime, star, record);
                        destroyed[record] = true;
                    }
                    continue;
                }
                if !state.visible {
                    continue;
                }
                if m & kind::REACH_TARGET != 0 {
                    if let Some(at) = handles.first().and_then(|h| runtime.world.position(*h)) {
                        set_player_at(runtime, at);
                    }
                } else if m & kind::TARGETS_DISCOVERED != 0 {
                    // As the inspection request marks a target it identifies
                    // (`mark_identified`): its flag and the group's bit.
                    println!("{label}: tick {tick:>6} script: identifying r{record}'s targets");
                    for h in handles {
                        if let Some(flags) = runtime.world.flags(h) {
                            runtime.world.set_flags(
                                h,
                                flags.union(mercs_sim::sensors::ContactFlags::IDENTIFIED),
                            );
                        }
                        runtime.world.mark_discovered(h, group);
                    }
                    destroyed[record] = true;
                } else if m & (kind::ALL_TARGETS_PASS | kind::TARGET_STATUS) != 0 {
                    println!("{label}: tick {tick:>6} script: destroying r{record}'s targets");
                    destroy_bound(runtime, star, record);
                    destroyed[record] = true;
                }
            }
        }
        Simulation::step(client, &idle);
        client.runtime.pilots[0].mech.sections = whole;
        let runtime = &client.runtime;
        let tick = runtime.tick - start;
        for (g, group) in runtime.mission.objectives.iter().enumerate() {
            for (r, objective) in group.iter().enumerate() {
                if statuses[g][r] != objective.status {
                    println!(
                        "{label}: tick {tick:>6} group {} record {r}: {:?} -> {:?}",
                        runtime.mission.spec.stars[g].group_index, statuses[g][r], objective.status
                    );
                    statuses[g][r] = objective.status;
                }
            }
            if stars[g] != runtime.mission.stars[g].status {
                println!(
                    "{label}: tick {tick:>6} group {} star: {:?} -> {:?}",
                    runtime.mission.spec.stars[g].group_index,
                    stars[g],
                    runtime.mission.stars[g].status
                );
                stars[g] = runtime.mission.stars[g].status;
            }
        }
        if seen.star_end.is_none() && runtime.mission.stars[star].status.is_terminal() {
            seen.star_end = Some((tick, runtime.mission.stars[star].status));
        }
        if seen.over_at.is_none() && runtime.mission_over() {
            seen.over_at = Some(tick);
            seen.reason = runtime.mission_end.reason().map(|r| format!("{r:?}"));
            println!("{label}: tick {tick:>6} mission over: {:?}", seen.reason);
        }
        if tick % period == 0 {
            let p = runtime.pilots[0].mech.position;
            println!(
                "{label}: tick {tick:>6} player at ({:.0}, {:.0}, {:.0}) star {:?}",
                p.x, p.y, p.z, runtime.mission.stars[star].status
            );
            for (record, o) in runtime.mission.spec.stars[star]
                .objectives
                .iter()
                .enumerate()
            {
                let state = &runtime.mission.objectives[star][record];
                if state.status == Status::Succeeded || o.requirement != Requirement::Mandatory {
                    continue;
                }
                let targets: Vec<String> = bound_of(runtime, star, record)
                    .iter()
                    .map(|h| describe(runtime, *h))
                    .collect();
                println!(
                    "{label}: tick {tick:>6}   holding r{record} kind {:#x} {:?} {} targets {targets:?}",
                    o.kind_mask,
                    state.status,
                    if state.visible { "shown" } else { "hidden" },
                );
            }
            for ai in &runtime.ai {
                let p = ai.mech.position;
                println!(
                    "{label}: tick {tick:>6}   ai group {} index {} at ({:.0}, {:.0}, {:.0}) state {} destroyed {}",
                    ai.group, ai.actor_index, p.x, p.y, p.z, ai.rules.state, ai.mech.destroyed
                );
            }
        }
        if seen.over_at.is_some_and(|at| tick > at + 2_000) {
            break;
        }
    }
    println!("{label}: {seen:?}");
    seen
}

/// The diagnostic: both presets, scripted, `MERCS_TICKS` (60,000) ticks.
#[test]
#[ignore = "needs original MW2.PRJ; a diagnostic"]
fn gra5_flown_by_its_records_diagnostic() {
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let ticks: i32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60_000);
    {
        use mercs_campaign::progression::ResourceSource;
        let scenario = archive
            .definition("gra5cam1")
            .and_then(|d| d.header.map(|h| h.scenario));
        println!("GRA5CAM1 launches {scenario:?}");
    }
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        for script in [Script::Win, Script::Lose] {
            let mut client = build(archive.bytes(), preset);
            fly(&format!("{name} {script:?}"), &mut client, ticks, script);
        }
    }
}

/// **Every campaign scene's player record that nothing can succeed**: a
/// mandatory protect (or timed order) with no deadline, which only its
/// clock could succeed, and no control record anywhere in the table that
/// succeeds it or the player's group. Such a record holds the end for
/// ever once the rest are done. One line a record; a diagnostic. Built
/// under Classic with the repairs alone, the rule before `RULE` 144, so the
/// census reads the tables as both builds do (mcc1's repair applied).
#[test]
#[ignore = "needs original MW2.PRJ; a diagnostic"]
fn records_nothing_can_succeed_census() {
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let bytes = archive.bytes();
    let scenes: Vec<String> =
        crate::assembly::mission_scenes(&crate::assembly::bwd_resources(bytes))
            .into_iter()
            .filter(|s| !s.to_ascii_lowercase().starts_with("mis"))
            .collect();
    let mut found = 0;
    for scene in &scenes {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let arguments = vec![scene.clone(), "--mech".to_owned(), "catapult".to_owned()];
        let sound = crate::audio::SoundHost::null(bytes);
        crate::campaign::pin_ruleset(Some(Ruleset {
            rules: mercs_campaign::ruleset::Rules {
                objective_repairs: mercs_campaign::ruleset::ObjectiveRepairs::Corrected,
                ..Ruleset::CLASSIC.rules
            },
            ..Ruleset::CLASSIC
        }));
        let built = crate::build_mission(
            bytes,
            &path,
            &arguments,
            Some("catapult".to_owned()),
            None,
            sound,
        );
        crate::campaign::pin_ruleset(None);
        let Some(built) = built.filter(|b| b.scene.eq_ignore_ascii_case(scene)) else {
            println!("never-census\t{scene}\tdoes not build");
            continue;
        };
        let mission = &built.client.runtime.mission;
        let Some(star) = mission.player_star() else {
            continue;
        };
        let group = mission.spec.stars[star].group_index;
        let controls: Vec<(u32, (u8, u8))> = mission
            .spec
            .stars
            .iter()
            .flat_map(|s| s.objectives.iter())
            .filter_map(|o| o.control_target.map(|t| (o.kind_mask, (t.group, t.record))))
            .collect();
        let group_succeeds = controls
            .iter()
            .any(|(m, (g, _))| m & kind::CONTROL_GROUP_SUCCEEDS != 0 && i32::from(*g) == group);
        for (record, o) in mission.spec.stars[star].objectives.iter().enumerate() {
            if o.requirement != Requirement::Mandatory || o.deadline_seconds > 0 {
                continue;
            }
            let clock_only = o.kind_mask & (kind::PROTECT_TARGETS | kind::TIMED_ORDER_MASK) != 0
                || o.kind_mask == 0;
            if !clock_only {
                continue;
            }
            let succeeded_by = controls.iter().any(|(m, (g, r))| {
                m & kind::CONTROL_OBJECTIVE_SUCCEEDS != 0
                    && i32::from(*g) == group
                    && usize::from(*r) == record
            });
            println!(
                "never-census\t{scene}\tgroup {group} record {record}\tkind {:#x}\t{}\tdeadline {}\tsucceeded by a control {succeeded_by}\tgroup succeeded by a control {group_succeeds}",
                o.kind_mask,
                if o.visible { "shown" } else { "hidden" },
                o.deadline_seconds,
            );
            if !succeeded_by && !group_succeeds {
                found += 1;
                println!(
                    "never-census\t{scene}\tgroup {group} record {record}\tNOTHING SUCCEEDS IT"
                );
            }
        }
    }
    println!(
        "never-census: {} scenes, {found} record(s) nothing succeeds",
        scenes.len()
    );
}

/// **gra5scn1 ends when its work is done, in both presets** (`RULE`
/// version 144, `mercs_sim::objective_repairs::CLOSERS`; Classic's column
/// too by the owner's word, "Yes, Classic too for GRA5"): flown as the
/// client builds a flight, the building identified and the three Mechs
/// destroyed, each preset's flight is won on that pass and over by the
/// end's latch, the hidden protect marked successful. The building
/// destroyed loses the contract in both.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn gra5_ends_won_and_lost_with_its_building_in_both_presets() {
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let ticks = 12_000;
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        let mut won = build(archive.bytes(), preset);
        let seen = fly(&format!("{name} Win"), &mut won, ticks, Script::Win);
        let (at, status) = seen
            .star_end
            .unwrap_or_else(|| panic!("{name}'s gra5 ends"));
        assert_eq!(status, Status::Succeeded, "{name}");
        assert!(at < 1_000, "{name}: on the pass the work is done: {at}");
        assert_eq!(seen.reason.as_deref(), Some("Objectives"), "{name}");
        assert!(seen.over_at.is_some(), "{name}");
        let mission = &won.runtime.mission;
        let star = mission.player_star().unwrap();
        assert_eq!(
            mission.objectives[star][1].status,
            Status::Succeeded,
            "{name}"
        );
        assert_eq!(
            mission.objectives[star][2].status,
            Status::Succeeded,
            "{name}"
        );
        assert_eq!(
            mission.objectives[star][3].status,
            Status::Succeeded,
            "{name}"
        );
        assert_eq!(mission.outcome(), Some(Status::Succeeded), "{name}");

        let mut client = build(archive.bytes(), preset);
        let seen = fly(&format!("{name} Lose"), &mut client, ticks, Script::Lose);
        let (_, status) = seen.star_end.expect("lost");
        assert_eq!(status, Status::Failed, "{name}");
        assert!(seen.over_at.is_some(), "{name}");
    }
}
