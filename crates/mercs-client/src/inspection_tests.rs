use super::*;

#[test]
#[ignore = "needs original MW2.PRJ"]
fn objectives_use_authored_player_text_and_live_state() {
    use mercs_sim::mission::Status;
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "wou1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(
        &bytes,
        &closure,
        &groups,
        &catalog,
        stand_ins(&campaign::flight_rules(None)),
    )
    .unwrap();
    runtime.step(&mercs_sim::mech::MechInput::default());
    let mut tables = assembly::mission_tables(&closure);
    let strings = |text: mercs_render::hud::ObjectiveText| -> Vec<String> {
        text.lines
            .iter()
            .take(usize::from(text.count))
            .map(|row| {
                let end = row.iter().position(|&c| c == 0).unwrap_or(row.len());
                String::from_utf8(row[..end].to_vec()).unwrap()
            })
            .collect()
    };
    let expected = vec![
        "Primary: In progress",
        "Recon Shutdown Mechs: In progress",
        "Nav-Gamma: Not started",
        "Time Remaining: 08:20",
    ];
    assert_eq!(
        strings(mercs_app::hud::objectives_text(
            &runtime.mission,
            runtime.tick,
            &tables
        )),
        expected
    );
    // The whole HUD bridge receives the descriptions, and real archive fonts
    // render the opening objectives at the three owner review resolutions.
    for (width, height) in [(640, 480), (960, 600), (1920, 1080)] {
        let mut state = mercs_app::hud::state_from_runtime(
            &runtime,
            None,
            &mercs_app::hud::HudSources {
                scene: "wou1scn1",
                actor_names: &report.actor_labels,
                actor_pilots: &report.actor_pilots,
                player_chassis: "",
                statics: &report.statics,
                objectives_shown: true,
                objective_tables: &tables,
                radar_mode: 0,
                radar_range: 0.0,
                pane_modes: [0; mercs_render::hud::PANE_COUNT],
                tracking: None,
                group_teams: &[],
            },
        );
        assert_eq!(strings(state.objectives.unwrap()), expected);
        // Isolate the in-flight overlay from the unrelated reactor warm-up.
        state.lifecycle = mercs_render::hud::Lifecycle::Running;
        let art = mercs_assets::hud_art::HudArt::load(&bytes, width, height).unwrap();
        let colours = neutral_hud_colours();
        let mut frame = mercs_render::raster::Framebuffer::new(width, height);
        frame.clear([12, 18, 24, 255]);
        hud_original::draw(
            &mut frame,
            &state,
            &hud_original::HudArtRef {
                art: &art,
                colours: &colours,
                scale: None,
            },
        );
        std::fs::create_dir_all("../../out/objectives-review").unwrap();
        std::fs::write(
            format!("../../out/objectives-review/wou1scn1-{width}x{height}.png"),
            mercs_render::png::encode_rgba(width, height, &frame.colour),
        )
        .unwrap();
    }
    // Join by group ID, not the position of either table or star. Enemy rows
    // and their deadlines must not leak into the player's list.
    tables.reverse();
    runtime.mission.spec.stars.swap(0, 1);
    runtime.mission.stars.swap(0, 1);
    runtime.mission.objectives.swap(0, 1);
    runtime.mission.current_objective.swap(0, 1);
    runtime.mission.spec.stars[0].deadline_seconds = 1;
    assert_eq!(
        strings(mercs_app::hud::objectives_text(
            &runtime.mission,
            runtime.tick,
            &tables
        )),
        expected
    );
    for (status, label) in [
        (Status::Pending, "Not started"),
        (Status::Active, "In progress"),
        (Status::Succeeded, "Complete"),
        (Status::Failed, "Failed"),
        (Status::TimedOut, "Out of time"),
    ] {
        runtime.mission.objectives[1][4].status = status;
        let lines = strings(mercs_app::hud::objectives_text(
            &runtime.mission,
            runtime.tick,
            &tables,
        ));
        assert_eq!(lines[1], format!("Recon Shutdown Mechs: {label}"));
    }
    runtime.mission.objectives[1][4].visible = false;
    runtime.mission.spec.stars[1].objectives[6].requirement =
        mercs_sim::mission::Requirement::Optional;
    let lines = strings(mercs_app::hud::objectives_text(
        &runtime.mission,
        runtime.tick,
        &tables,
    ));
    assert!(!lines.iter().any(|line| line.contains("Recon")));
    assert!(
        lines
            .iter()
            .any(|line| line == "Nav-Gamma (optional): Not started")
    );
    let max_named = assembly::mission_scenes(&resources)
        .iter()
        .flat_map(|scene| assembly::mission_tables(&assembly::closure_of(&resources, scene)))
        .map(|table| {
            table
                .records
                .iter()
                .filter(|r| !r.description.trim().is_empty())
                .count()
        })
        .max()
        .unwrap();
    assert!(
        max_named + 2 <= mercs_render::hud::OBJECTIVE_LINES,
        "all {max_named} authored descriptions and the header/timer must fit"
    );
    println!(
        "Authored HUD objectives verified; largest table has {max_named} named records; 3 archive-font captures written"
    );
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn wou1scn1_three_lancemates_preserve_friendly_scan_targets() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "wou1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, mut report) = assembly::assemble(
        &bytes,
        &closure,
        &groups,
        &catalog,
        stand_ins(&campaign::flight_rules(None)),
    )
    .unwrap();
    let archive = mercs_shell::Archive::open(bytes.clone()).unwrap();
    use mercs_campaign::progression::ResourceSource;
    let slot = mercs_campaign::career::LanceSlot {
        mech: mercs_campaign::career::Mech {
            identity: None,
            chassis_key: "tbr".into(),
            designation: "tbr00std".into(),
            era_year: 3050,
            technology_base: 0,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: archive.mek("tbr00std").unwrap(),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
        },
        person: None,
        person_name: "Test pilot".into(),
        attributes: [0; 8],
        livery: None,
    };
    let launch = mercs_campaign::career::Launch {
        generated: None,
        crest: None,
        scene: "wou1scn1".into(),
        player: slot.clone(),
        lance: vec![slot; 3],
        aerotech: None,
        star_index: 0,
        ruleset: mercs_campaign::ruleset::Ruleset::ENHANCED,
    };
    campaign::apply_launch(&mut runtime, &mut report, &bytes, &launch, 1.0);
    use mercs_sim::{
        ai::{ActorAllegiance, AiState},
        sensors::ContactFlags,
    };
    let friends: Vec<_> = (1..=3).map(|i| runtime.actor_handles[i].unwrap()).collect();
    for target in &friends {
        assert_eq!(
            runtime
                .world
                .actors
                .get(i32::from(target.slot()))
                .unwrap()
                .allegiance,
            Some(ActorAllegiance::PlayerAligned)
        );
    }
    let place_near = |runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
                      target: mercs_sim::ai::TargetHandle| {
        let position = runtime
            .world
            .actors
            .get(i32::from(target.slot()))
            .unwrap()
            .position;
        runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 {
            z: position.z - 15_000.0,
            ..position
        };
        for (seat, actor) in runtime
            .ai
            .iter_mut()
            .filter(|a| a.group == runtime.pilots[0].group)
            .enumerate()
        {
            actor.mech.position = mercs_sim::movement::Vector3 {
                x: position.x + (seat as f32 + 1.0) * 2_000.0,
                z: position.z - 18_000.0,
                ..position
            };
        }
    };
    let assert_safe = |runtime: &mercs_sim::mission_runtime::MissionRuntime| {
        assert!(!runtime.mission.stars[0].status.is_failure());
        for target in &friends {
            assert!(
                !runtime
                    .world
                    .flags(*target)
                    .unwrap()
                    .intersects(ContactFlags::DESTRUCTION_A.union(ContactFlags::DESTRUCTION_B))
            );
        }
        for actor in runtime
            .ai
            .iter()
            .filter(|a| a.group == runtime.pilots[0].group)
        {
            assert!(
                actor.mech.last_shots.is_empty(),
                "lancemate fired among the inspection targets"
            );
            if matches!(actor.rules.state, s if s == AiState::Target as i16 || s == AiState::Attack as i16)
            {
                assert!(
                    !friends.iter().any(|t| t.0 == actor.rules.targets.working),
                    "friendly scan target assigned for attack"
                );
            }
        }
    };
    place_near(&mut runtime, friends[0]);
    // Stay inside firing range long enough for a mistaken assignment to shoot.
    for _ in 0..4_000 {
        runtime.step(&mercs_sim::mech::MechInput::default());
        assert_safe(&runtime);
    }
    assert_eq!(
        runtime
            .ai
            .iter()
            .filter(|a| a.group == runtime.pilots[0].group)
            .count(),
        3
    );
    for (i, target) in friends.iter().enumerate() {
        place_near(&mut runtime, *target);
        runtime.pilots[0].lock = Some(*target);
        // **As `TARGET_AT_RETICLE` holds it.** The scan targets are parked, and
        // since the validators were recovered (2026-09-17) a dormant actor is
        // kept only with the bypass latch set; a handle written with the latch
        // clear is dropped by the next identification step.
        runtime.pilots[0].restriction_bypass = true;
        runtime.request_inspect(0);
        runtime.step(&mercs_sim::mech::MechInput::default());
        assert_eq!(
            runtime.pilots[0].acquisition_result,
            mercs_sim::sensors::AcquisitionResult::NewlyIdentified
        );
        // The original's success arm is the HUD tone and the readout swap,
        // not a spoken line (`0x10065AFF`).
        assert!(
            runtime
                .sounds
                .iter()
                .any(|r| r.resource == mercs_sim::audio::HUD_ON_SOUND)
        );
        assert!(runtime.pilots[0].inspection_readout.is_some());
        assert!(runtime.mission.objectives[0][i + 1].status.is_success());
        assert_safe(&runtime);
        for _ in 0..250 {
            runtime.step(&mercs_sim::mech::MechInput::default());
            assert_safe(&runtime);
        }
    }
    assert_eq!(
        runtime.issue_order(0, mercs_sim::command_computer::ALL_POINTS, 1),
        3
    );
    for _ in 0..500 {
        runtime.step(&mercs_sim::mech::MechInput::default());
        assert_safe(&runtime);
    }
    // The fix must preserve combat orders: the lance can still attack an enemy.
    let enemy = runtime.actor_handles[4].unwrap();
    runtime.pilots[0].lock = Some(enemy);
    assert_eq!(
        runtime.issue_order(0, mercs_sim::command_computer::ALL_POINTS, 2),
        3
    );
    assert!(
        runtime
            .ai
            .iter()
            .filter(|a| a.group == runtime.pilots[0].group)
            .all(|a| a.rules.targets.working == enemy.0 && a.rules.state == AiState::Target as i16)
    );
    println!(
        "wou1scn1: 3 campaign lancemates, 3 friendly scans completed, 5,253 safe ticks; Engage at Will and explicit Attack remain available"
    );
}
