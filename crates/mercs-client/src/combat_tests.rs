use super::*;
use mercs_campaign::progression::ResourceSource;
use mercs_campaign::{combat, lab, save};

fn archive() -> Archive {
    Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap()
}

/// **A recorded flight replays exactly** (scripted scenes, phase 1;
/// `flight_record`): a scripted flight with throttle, turns and fire, a
/// target, a weapon change, nav steps and a viewer that moves every few
/// steps is recorded, its mission built again from the recording, and every
/// checkpoint of the replay matches. **The controls**: the same recording
/// with an input taken out or changed must be reported as drifting.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_recorded_flight_replays_exactly() {
    use crate::flight_record::SimInput;
    use mercs_app::runner::Simulation;
    let archive = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let sound = crate::audio::SoundHost::null(archive.bytes());
    let Some(MissionBuild {
        mut client, scene, ..
    }) = build_mission(archive.bytes(), &path, &[], None, None, sound)
    else {
        panic!("the mission should build")
    };
    let folder = std::env::temp_dir().join("mercs-flight-test");
    client.flight_recording = crate::flight_recording(
        &folder,
        &scene,
        archive.bytes().len(),
        &[],
        None,
        None,
        &client.runtime,
    );
    // The header names the relief's recipe as `build_mission` writes it for a
    // flight it records (and `standard_run` for its own): since R8 Enhanced
    // flies the relief by default, and a recording that names none replays
    // under recipe 1.
    if let Some(recording) = client.flight_recording.as_mut() {
        recording
            .flight
            .header
            .set_relief_recipe(Some(crate::relief_recipe::in_force().version()));
    }
    assert!(client.flight_recording.is_some());
    // Twenty seconds: the reactor starts (a mission opens powered down),
    // then the Mech walks, turns and fires.
    let steps = 20 * 181;
    for step in 0..steps {
        let actions = mercs_app::input::ActionState {
            throttle: 1.0,
            turn: if (step / 200) % 2 == 0 { 0.4 } else { -0.4 },
            torso_pan: ((step as f32) / 90.0).sin() * 0.5,
            fire: step % 300 > 150,
            ..Default::default()
        };
        match step {
            30 => {
                client.sim_input(SimInput::TargetNearest);
            }
            60 => {
                client.sim_input(SimInput::SelectWeapon(Some(1)));
            }
            400 => {
                client.sim_input(SimInput::NavPoint { forward: true });
            }
            // A shutdown, which stops the Mech: an input no flight ignores.
            2715 => {
                client.sim_input(SimInput::PowerToggle);
            }
            _ => {}
        }
        if step % 3 == 0 {
            let at = client.runtime.pilots[0].mech.position;
            let swing = step as f32 * 7.0;
            client.sim_input(SimInput::Viewer([
                at.x + swing,
                at.y + 900.0,
                at.z - 3000.0,
            ]));
        }
        client.step(&actions);
    }
    let walked = client.runtime.pilots[0].mech.position;
    println!(
        "flight test: the Mech walked to ({:.0}, {:.0}), power {}",
        walked.x, walked.z, client.runtime.pilots[0].mech.power.state
    );
    let mut recording = client.flight_recording.take().unwrap();
    let flight = recording.flight.clone();
    recording.flight.end_tick = 0; // a test writes nothing
    drop(recording);
    assert_eq!(flight.checkpoints.len(), 20, "a checkpoint a second");

    let replay = |flight: crate::flight_record::Flight| {
        let sound = crate::audio::SoundHost::null(archive.bytes());
        let mut built = crate::replay_mission(archive.bytes(), &path, flight, sound)
            .expect("the recording's mission builds");
        let idle = mercs_app::input::ActionState::default();
        for _ in 0..steps {
            built.client.step(&idle);
        }
        let playback = built.client.flight_playback.take().unwrap();
        (playback.diverged_at, playback.matched)
    };
    assert_eq!(
        replay(flight.clone()),
        (None, 20),
        "every checkpoint matches"
    );

    // **The controls**: the shutdown left out, one step turned the other
    // way, the weapon change left out, each caught by the checkpoints.
    // (Leaving out the target proves nothing here: no enemy is in range at
    // step 30, so the key takes none.)
    let mut powered = flight.clone();
    powered
        .inputs
        .retain(|recorded| recorded.input != SimInput::PowerToggle);
    assert!(replay(powered).0.is_some(), "a missing input is caught");
    let mut turned = flight.clone();
    let at = turned
        .actions
        .iter()
        .position(|(tick, _)| *tick == 2000)
        .expect("the torso's sweep changes the actions every step");
    let json = serde_json::to_string(&turned.actions[at]).unwrap();
    let flipped = if json.contains("\"turn\":0.4") {
        json.replace("\"turn\":0.4", "\"turn\":-0.4")
    } else {
        json.replace("\"turn\":-0.4", "\"turn\":0.4")
    };
    assert_ne!(json, flipped, "a turn at tick 2000, walking");
    turned.actions[at] = serde_json::from_str(&flipped).unwrap();
    assert!(replay(turned).0.is_some(), "a changed action is caught");
    let mut unselected = flight.clone();
    unselected
        .inputs
        .retain(|recorded| recorded.input != SimInput::SelectWeapon(Some(1)));
    assert!(
        replay(unselected).0.is_some(),
        "the weapon change is caught"
    );
    // For the record, not asserted: whether the camera's eye reached the
    // simulation in this flight (its trails draw from the random stream).
    let mut unseen = flight.clone();
    unseen
        .inputs
        .retain(|recorded| !matches!(recorded.input, SimInput::Viewer(_)));
    println!(
        "flight test: without the recorded viewer the replay drifted at {:?}",
        replay(unseen).0
    );
}

/// **A scene plays its shots over its flight** (scripted scenes, phase 3):
/// a recorded flight, a take and keyframes written beside it; the scene runs
/// ahead to its start unseen, then the outside camera at its orbit, the
/// keyframes eased between their poses, the cockpit, the take, and its end;
/// and the flight under it still replays to every checkpoint.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_scene_plays_its_shots_over_its_flight() {
    use mercs_app::runner::Simulation;
    let archive = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let folder = std::env::temp_dir().join("mercs-scene-play-test");
    let _ = std::fs::remove_dir_all(&folder);
    let sound = crate::audio::SoundHost::null(archive.bytes());
    let Some(MissionBuild {
        mut client, scene, ..
    }) = build_mission(archive.bytes(), &path, &[], None, None, sound)
    else {
        panic!("the mission should build")
    };
    client.flight_recording = crate::flight_recording(
        &folder,
        &scene,
        archive.bytes().len(),
        &[],
        None,
        None,
        &client.runtime,
    );
    let walk = mercs_app::input::ActionState {
        throttle: 1.0,
        turn: 0.3,
        ..Default::default()
    };
    // Flown as a mission started for play: its first input is weapon 1
    // (ADR 0260, 2026-12-08), recorded at the flight's head.
    let mut app = crate::App::new(client, None, None);
    for _ in 0..10 * 181 {
        app.client.step(&walk);
    }
    let flight_path = app.client.flight_recording.as_ref().unwrap().path.clone();
    drop(app); // writes the flight
    assert!(flight_path.exists(), "the flight is written");

    let pose = |x: f32| crate::scene::Pose {
        eye: [x, 5000.0, 80000.0],
        heading: 90.0,
        pitch: -10.0,
        zoom: 1.0,
    };
    let take = crate::scene::Take {
        poses: vec![(7 * 181, pose(1000.0)), (8 * 181, pose(2000.0))],
    };
    std::fs::write(
        folder.join("pass.json"),
        serde_json::to_string(&take).unwrap(),
    )
    .unwrap();
    let scene_text = format!(
        r#"{{
            "flight": "{}",
            "start": 2.0,
            "end": 8.0,
            "shots": [
                {{"at": 2.0, "camera": {{"outside": {{"orbit": 150.0}}}}}},
                {{"at": 4.0, "camera": {{"keyframes": {{"keys": [
                    {{"t": 4.0, "eye": [0, 5000, 80000], "heading": 0, "pitch": 0}},
                    {{"t": 6.0, "eye": [400, 5000, 80000], "heading": 0, "pitch": 0}}
                ]}}}}, "hud": true}},
                {{"at": 6.0, "camera": "cockpit"}},
                {{"at": 7.0, "camera": {{"take": {{"file": "pass.json"}}}}}}
            ]
        }}"#,
        flight_path.file_name().unwrap().to_string_lossy()
    );
    let scene_path = folder.join("scene.json");
    std::fs::write(&scene_path, scene_text).unwrap();

    let loaded = crate::scene::Loaded::load(&scene_path).expect("the scene loads");
    let flight = crate::flight_record::Flight::load(&loaded.flight).expect("its flight loads");
    assert_eq!(
        flight.inputs.first().map(|r| (r.tick, r.input)),
        Some((0, crate::flight_record::SimInput::SelectWeapon(Some(0)))),
        "the start's weapon at the flight's head"
    );
    let end = flight.end_tick;
    let sound = crate::audio::SoundHost::null(archive.bytes());
    let mut built = crate::replay_mission(archive.bytes(), &path, flight, sound).unwrap();
    assert!(
        !built.client.select_start_weapon(),
        "a replay adds no start of its own"
    );
    crate::start_scene(&mut built.client, loaded, end);
    assert_eq!(built.client.runtime.tick, 2 * 181, "run ahead to its start");
    let mut app = crate::App::new(built.client, None, None);
    let idle = mercs_app::input::ActionState::default();
    let at = |app: &mut crate::App, seconds: f32| {
        while (app.client.runtime.tick as f32) < seconds * 181.0 {
            app.client.step(&idle);
            app.scene_frame();
        }
    };
    at(&mut app, 3.0);
    assert_eq!(app.view, crate::ViewMode::Chase);
    assert_eq!(app.client.outside.orbit, 150.0);
    assert!(app.client.scene_camera.is_none() && app.client.hud_hidden);
    at(&mut app, 5.0);
    let middle = app.client.scene_camera.expect("the keyframes' pose");
    assert!(
        (middle.eye[0] - 200.0).abs() < 5.0,
        "eased half way: {middle:?}"
    );
    assert!(!app.client.hud_hidden, "this shot shows the HUD");
    at(&mut app, 6.5);
    assert_eq!(app.view, crate::ViewMode::Cockpit);
    at(&mut app, 7.5);
    let taken = app.client.scene_camera.expect("the take's pose");
    assert!(
        (taken.eye[0] - 1500.0).abs() < 10.0,
        "between its frames: {taken:?}"
    );
    at(&mut app, 8.2);
    assert!(app.client.scene.as_ref().unwrap().over);
    let playback = app.client.flight_playback.as_ref().unwrap();
    assert!(playback.diverged_at.is_none() && playback.matched >= 8);
}

/// **The outside camera says so on its first frame, alive** (line 17,
/// *External camera engaged*), once, and again after the ordnance view or
/// any other camera has held the view; and **the drawn view's zoom**, whose
/// change plays `VIEWZOOM`: the cockpit's step, 1.0 outside.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_outside_camera_announces_itself_and_the_view_zoom_is_the_drawn_one() {
    use mercs_app::runner::Simulation;
    use mercs_render::camera::ViewMode;
    let archive = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let actions = mercs_app::input::ActionState::default();
    let sound = crate::audio::SoundHost::null(archive.bytes());
    let Some(MissionBuild { mut client, .. }) =
        build_mission(archive.bytes(), &path, &[], None, None, sound)
    else {
        panic!("the mission should build")
    };
    let line17 = |client: &crate::Client| {
        client
            .runtime
            .messages
            .iter()
            .filter(|m| m.line == mercs_sim::messages::computer::EXTERNAL_CAMERA)
            .count()
    };
    client.step(&actions);
    client.step_outside_camera(ViewMode::Cockpit, [0.0; 3], Default::default());
    assert_eq!(line17(&client), 0, "not in the cockpit");
    client.step_outside_camera(ViewMode::Chase, [0.0; 3], Default::default());
    assert_eq!(line17(&client), 1, "the first outside frame");
    client.step_outside_camera(ViewMode::Chase, [0.0; 3], Default::default());
    assert_eq!(line17(&client), 1, "once");

    client.cockpit_zoom = 2;
    assert_eq!(client.view_zoom(ViewMode::Cockpit), 4.0);
    assert_eq!(client.view_zoom(ViewMode::Chase), 1.0);
    client.sound_view_zoom(ViewMode::Cockpit);
    client.sound_view_zoom(ViewMode::Chase);
    assert_eq!(client.last_view_zoom, Some(1.0));
}

/// **The camera leaves the cockpit at the Mech's destruction** (E9, part
/// 4): under the Enhanced HUD after the 1.8 s hold and not before, once;
/// without it on the next frame, as the original. The owner's flight of
/// 2026-10-01 saw the failure and no cut.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_camera_leaves_the_cockpit_after_the_death_hold() {
    use crate::boot;
    use mercs_app::runner::Simulation;
    let archive = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let actions = mercs_app::input::ActionState::default();
    for (enhanced, hold) in [(true, boot::DEATH_HOLD_SECONDS), (false, 0.0)] {
        let sound = crate::audio::SoundHost::null(archive.bytes());
        let Some(MissionBuild { mut client, .. }) =
            build_mission(archive.bytes(), &path, &[], None, None, sound)
        else {
            panic!("the mission should build")
        };
        // After the build, which sets the flight's own.
        crate::enhanced_hud::set_enabled(enhanced);
        for _ in 0..20 {
            client.step(&actions);
            assert!(!client.leave_cockpit_due(), "not while it lives");
        }
        client.runtime.pilots[0].mech.destroyed = true;
        let hold_ticks = (hold * boot::TICKS_PER_SECOND).ceil() as i32;
        let mut left = Vec::new();
        for step in 0..hold_ticks + 40 {
            client.step(&actions);
            if client.leave_cockpit_due() {
                left.push(step);
            }
        }
        assert_eq!(left.len(), 1, "once, enhanced {enhanced}: {left:?}");
        let tick: i32 = left[0];
        assert!(
            (tick - hold_ticks).abs() <= 1,
            "at the hold, enhanced {enhanced}: step {tick} against {hold_ticks}"
        );
        // **Then the original's outside camera** (mode 1): its first frame
        // at the cockpit's eye, easing out; the orbit forced a quarter
        // degree a tick until two seconds after the cut, then still.
        client.step_outside_camera(
            mercs_render::camera::ViewMode::Cockpit,
            [0.0; 3],
            Default::default(),
        );
        let eye = client.last_eye;
        let since_cut = client.runtime.tick - client.boot_watch.left_at.expect("the cut");
        let orbit = client.outside.orbit;
        client.step(&actions);
        client.step_outside_camera(
            mercs_render::camera::ViewMode::Chase,
            [0.0; 3],
            Default::default(),
        );
        let first = client.placement(mercs_render::camera::ViewMode::Chase).eye;
        let d = client.outside.distance;
        assert!(d > 0.0);
        assert!(
            first.minus(eye).length() < 0.1 * d,
            "out of the eye: {first:?} against {eye:?}, {d}"
        );
        for _ in 0..500 {
            client.step(&actions);
            client.step_outside_camera(
                mercs_render::camera::ViewMode::Chase,
                [0.0; 3],
                Default::default(),
            );
        }
        let turned = (client.outside.orbit - orbit).rem_euclid(360.0);
        let forced = (crate::DEATH_ORBIT_TICKS - since_cut) as f32 * 0.25;
        assert!(
            (turned - forced).abs() <= 0.5,
            "turned {turned} against {forced}, enhanced {enhanced}"
        );
    }
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn combat_return_normalizes_durability_and_reloads_only_surviving_bins() {
    // a_salvage_record_undoes_the_durability_lever_on_structure_too
    // **A salvage record is in the chassis's own figures**, structure included,
    // whatever the durability lever. The owner stored a salvaged Timber Wolf
    // at 222 structure of 114: the record undid the lever on armour only.
    {
        let archive = archive();
        let before = archive.mek("tbr00std").unwrap();
        let chassis = chassis_of(archive.bytes(), "tbr", "tbr00std");
        let authored: [[i32; 3]; 8] = std::array::from_fn(|i| {
            let p = &before.pieces[i];
            [p.armor, p.rear_armor, p.internal]
        });
        for scale in [1.0, 2.0, 4.0] {
            let state =
                assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, scale)
                    .unwrap();
            assert_eq!(
                super::recovery_sections(&state),
                authored,
                "a_salvage_record_undoes_the_durability_lever_on_structure_too: an untouched Timber Wolf at scale {scale}"
            );
        }
    }
    // combat_duplicate_bin_codes_keep_each_surviving_record_on_return
    {
        let archive = archive();
        let mut before = archive.mek("tbr00std").unwrap();
        before.ammunition.push(before.ammunition[0].clone());
        before.ammunition_count += 1;
        let chassis = chassis_of(archive.bytes(), "tbr", "tbr00std");
        let mut state =
            assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, 1.0).unwrap();
        state.ammunition_loads[0].rounds = 0;
        let returned = combat::returned_config(&before, &state);
        assert_eq!(
            returned.ammunition.len(),
            before.ammunition.len() - 1,
            "combat_duplicate_bin_codes_keep_each_surviving_record_on_return"
        );
        assert_eq!(
            returned
                .ammunition
                .iter()
                .filter(|a| a.ammunition_code == before.ammunition[0].ammunition_code)
                .count(),
            1,
            "combat_duplicate_bin_codes_keep_each_surviving_record_on_return"
        );
        assert!(
            !returned.pieces.iter().any(|p| p
                .active_critical_slots()
                .contains(&(before.ammunition[0].ammunition_code as u16))),
            "combat_duplicate_bin_codes_keep_each_surviving_record_on_return: original writer removes the shared critical code if either duplicate is spent"
        );
    }
    let archive = archive();
    let before = archive.mek("tbr00std").unwrap();
    let chassis = chassis_of(archive.bytes(), "tbr", "tbr00std");
    for scale in [0.5, 1.0, 4.0] {
        let state = assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, scale)
            .unwrap();
        assert_eq!(
            combat::returned_config(&before, &state),
            before,
            "untouched scale {scale}"
        );
    }
    let mut state =
        assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, 4.0).unwrap();
    assert!(state.ammunition_loads.len() >= 2);
    let first = state.ammunition_loads[0];
    let second = state
        .ammunition_loads
        .iter()
        .position(|l| l.code != first.code && l.class_index == first.class_index)
        .unwrap();
    let aggregate = state
        .ammunition
        .iter_mut()
        .find(|b| b.class_index == first.class_index)
        .unwrap();
    for _ in 0..first.rounds + 1 {
        assert!(
            mercs_sim::ammunition::Supply::Tracked {
                bin: aggregate,
                loads: &mut state.ammunition_loads
            }
            .spend()
        );
    }
    assert_eq!(state.ammunition_loads[0].rounds, 0);
    assert_eq!(state.ammunition_loads[second].rounds, first.rounds - 1);
    let returned = combat::returned_config(&before, &state);
    assert_eq!(returned.ammunition.len(), before.ammunition.len() - 1);
    assert!(
        !returned
            .pieces
            .iter()
            .any(|p| p.active_critical_slots().contains(&first.code))
    );
    assert_eq!(
        returned.weapons, before.weapons,
        "empty bins do not remove launchers"
    );
    let relaunch =
        assembly::mech_from_config(archive.bytes(), &chassis, &returned, &catalog, 4.0).unwrap();
    assert!(
        !relaunch
            .ammunition_loads
            .iter()
            .any(|l| l.code == first.code)
    );
    assert_eq!(
        relaunch.ammunition_in(state.ammunition_loads[second].code),
        first.rounds,
        "partial surviving ton refills on launch"
    );
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn combat_live_section_losses_save_repair_atomically_and_relaunch() {
    let archive = archive();
    let root = std::env::temp_dir().join(format!("mercs-combat-return-{}", std::process::id()));
    let store = SaveStore::new(root);
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.unit_name = "Combat persistence test".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&archive);
    shell.finish_cinematic();
    let mut before = shell.career.as_ref().unwrap().hangar[0].config.clone();
    let mech = &shell.career.as_ref().unwrap().hangar[0];
    let chassis = chassis_of(archive.bytes(), &mech.chassis_key, &mech.designation);
    let identity = mech.identity.unwrap();
    let mut state =
        assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, 4.0).unwrap();
    let weapon = before
        .weapons
        .iter()
        .find(|w| {
            before.pieces.iter().any(|p| {
                p.active_critical_slots()
                    .contains(&(w.equipment_code as u16))
            })
        })
        .unwrap()
        .equipment_code as u16;
    for slots in &mut state.critical_slots {
        slots.retain(|&c| c != weapon);
    }
    let ammo = state.ammunition_loads[0].code;
    state.empty_ammunition(ammo);
    state.sections[2].front_armor -= 8.0;
    let returned = combat::returned_config(&before, &state);
    assert!(returned.pieces.iter().all(|p| p.internal > 0));
    assert!(
        !returned
            .weapons
            .iter()
            .any(|w| w.equipment_code == u32::from(weapon))
    );
    shell.select_offer(0);
    review_briefing(&mut shell, &archive);
    assert!(matches!(shell.launch(), Effect::Launch(_)));
    // This fixture tests terminal-return customisation. The separate deployment
    // suite exercises intermediate repairs with the onboard customisation lock.
    shell.contract.as_mut().unwrap().campaign_type_selector = 2;
    shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: settled_success(1),
        handoff: CareerHandoff {
            status: mercs_shell::shell::PILOT_ALIVE,
            kills_first: 0,
            kills_second: 0,
        },
        recovery: Vec::new(),
        damage: vec![MechDamage {
            grouping: None,
            identity,
            configuration: Some(returned.clone()),
            sections: [SectionReport::default(); 8],
        }],
    });
    let autosaved = store.load(mercs_shell::saves::AUTOSAVE).unwrap();
    assert_eq!(autosaved.career.hangar[0].config, returned);
    assert_eq!(
        autosaved.career.hangar[0].repair_config.as_ref(),
        Some(&before)
    );
    let file = save::SaveFile::new(
        shell.career.take().unwrap(),
        shell.ruleset,
        shell.contract.take(),
    );
    store.save("combat_roundtrip", &file).unwrap();
    shell.install(store.load("combat_roundtrip").unwrap());
    assert_eq!(shell.career.as_ref().unwrap().hangar[0].config, returned);
    assert_eq!(
        shell.career.as_ref().unwrap().hangar[0]
            .repair_config
            .as_ref(),
        Some(&before)
    );
    assert!(matches!(
        shell.continue_from_debrief(&archive),
        Effect::Saved(_)
    ));
    shell.finish_cinematic();
    assert!(!shell.deployed());
    shell.select_tab(mercs_shell::Tab::MechLab);
    assert!(
        shell
            .mechlab_view(&archive)
            .sections
            .iter()
            .flat_map(|s| &s.criticals)
            .any(|c| c.label.starts_with("Lost "))
    );
    let unchanged = shell.career.clone();
    shell.lab_armour(3, lab::ArmourSide::Front, -1);
    shell.discard_mechlab();
    assert_eq!(
        shell.career, unchanged,
        "discard does not adopt repair targets"
    );
    shell.select_tab(mercs_shell::Tab::MechLab);
    shell.lab_armour(3, lab::ArmourSide::Front, -1);
    shell.accept_mechlab();
    before.pieces[3].armor -= 1;
    assert_eq!(
        shell.career.as_ref().unwrap().hangar[0]
            .repair_config
            .as_ref(),
        Some(&before),
        "accepted armour edit keeps unrelated critical losses repairable"
    );
    assert!(
        !shell.career.as_ref().unwrap().hangar[0]
            .config
            .weapons
            .iter()
            .any(|w| w.equipment_code == u32::from(weapon))
    );
    shell.select_tab(mercs_shell::Tab::Repair);
    shell.queue_all_repairs();
    let career = shell.career.as_mut().unwrap();
    career.balance = 20_000_000;
    career.inventory.clear();
    let quote = lab::repair_plan(career, &career.hangar[0], &before, [true; 8]);
    assert!(quote.needs.iter().any(|n| n.missing));
    let unchanged = career.clone();
    assert!(lab::repair_commit(career, 0, &before, [true; 8]).is_err());
    assert_eq!(*career, unchanged);
    for n in quote.needs.iter().filter(|n| n.missing) {
        career.inventory.push(mercs_campaign::career::Item {
            class: n.class,
            catalog_index: n.catalog_index,
            value: 1,
            installed: None,
            damaged: false,
        });
    }
    shell.commit_repairs(&archive);
    let repaired = shell.career.as_ref().unwrap();
    assert_eq!(repaired.hangar[0].config, before);
    let balance = repaired.balance;
    shell.queue_all_repairs();
    shell.commit_repairs(&archive);
    assert_eq!(shell.career.as_ref().unwrap().balance, balance);
    let relaunched = assembly::mech_from_config(
        archive.bytes(),
        &chassis,
        &shell.career.as_ref().unwrap().hangar[0].config,
        &catalog,
        4.0,
    )
    .unwrap();
    assert_eq!(combat::returned_config(&before, &relaunched), before);
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn combat_jettison_keeps_weapons_and_an_unarmed_owned_mech_still_builds() {
    let archive = archive();
    let before = archive.mek("tbr00std").unwrap();
    let chassis = chassis_of(archive.bytes(), "tbr", "tbr00std");
    let mut state =
        assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, 1.0).unwrap();
    let mut dumped = 0;
    for i in 0..state.slots.len() {
        dumped += usize::from(state.jettison_ammunition(Some(i)));
    }
    assert!(dumped > 0);
    let returned = combat::returned_config(&before, &state);
    assert_eq!(returned.weapons, before.weapons);
    assert!(returned.ammunition.is_empty());
    for slots in &mut state.critical_slots {
        slots.retain(|&c| c >= 7000);
    }
    let unarmed = combat::returned_config(&before, &state);
    assert!(unarmed.weapons.is_empty());
    assert!(
        assembly::mech_from_config(archive.bytes(), &chassis, &unarmed, &catalog, 1.0).is_some()
    );
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn combat_refit_reuses_a_lost_code_without_resurrecting_its_old_mount() {
    let archive = archive();
    let reference = archive.mek("tbr00std").unwrap();
    let weapon = reference.weapons[0].clone();
    let code = weapon.equipment_code as u16;
    let mut damaged = reference.clone();
    damaged
        .weapons
        .retain(|w| w.equipment_code != weapon.equipment_code);
    damaged.weapon_count -= 1;
    for p in &mut damaged.pieces {
        for c in &mut p.critical_slots {
            if *c == code {
                *c = 0;
            }
        }
    }
    let mut unchanged = reference.clone();
    combat::refit_reference(&damaged, &damaged, &mut unchanged);
    assert_eq!(
        unchanged, reference,
        "unrelated refit preserves the lost mount's repair target"
    );
    let mut edited = damaged.clone();
    edited.weapons.push(weapon);
    edited.weapon_count += 1;
    let old_section = reference
        .pieces
        .iter()
        .position(|p| p.active_critical_slots().contains(&code))
        .unwrap();
    let new_section = if old_section == 4 { 5 } else { 4 };
    let slot = edited.pieces[new_section]
        .active_critical_slots()
        .iter()
        .position(|&c| c == 0)
        .unwrap();
    edited.pieces[new_section].critical_slots[slot] = code;
    let mut target = reference.clone();
    combat::refit_reference(&damaged, &edited, &mut target);
    assert!(
        !target.pieces[old_section]
            .active_critical_slots()
            .contains(&code)
    );
    assert_eq!(target.pieces[new_section].critical_slots[slot], code);
    assert_eq!(
        target
            .weapons
            .iter()
            .filter(|w| w.equipment_code == u32::from(code))
            .count(),
        1
    );
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn combat_archive_bin_census() {
    let archive = archive();
    let group = mercs_formats::prj_directory::parse_group(archive.bytes(), "MEK").unwrap();
    let mut checked = 0;
    let mut duplicates = Vec::new();
    for symbol in group.symbols {
        let Some(config) = archive.mek(&symbol.name) else {
            continue;
        };
        let mut codes = std::collections::BTreeSet::new();
        for bin in &config.ammunition {
            if !codes.insert(bin.ammunition_code) {
                duplicates.push(symbol.name.to_ascii_uppercase());
            }
            assert_eq!(
                (bin.ammunition_code - 10000) / 100,
                bin.weapon_code / 100,
                "{}",
                symbol.name
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 291);
    duplicates.sort();
    assert_eq!(duplicates, ["ARO01STD", "ARO02STD", "TUR00MGU"]);
    println!("Physical ammunition census: {checked} MEKs, 3 authored duplicate-code records");
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn random_contract_missions_assemble_with_enemies_and_objectives() {
    // random_contracts_bind_their_records
    // **G13's census over random contracts**: a contract binds the
    // generator's resources, not the archive's `mis*` templates, so the records
    // that bind nothing there are counted here. Every such record is answered
    // on its first evaluation under `RULE` 61 (`mercs_sim::unbound_targets`),
    // so none of them may be a mandatory protect of the player's group, which
    // would fail the contract at its first second.
    {
        let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
        let archive = archive()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let base = assembly::bwd_resources(archive.bytes());
        let mut unbound = 0;
        let mut records = 0;
        for year in [3044, 3046, 3048, 3050, 3054] {
            for seed in [1, 10000, 32202, 65000, 7654321] {
                let generated =
                    mercs_campaign::random_contract::generate("RAN1CAM1", year, seed, &archive)
                        .unwrap();
                let mut resources = base.clone();
                resources.extend(generated.resources.clone());
                let closure = assembly::closure_of(&resources, "ran1scn1");
                let groups = mercs_assets::groups::assemble(&closure, |_| None);
                let (runtime, _) = assembly::assemble(
                    archive.bytes(),
                    &closure,
                    &groups,
                    &catalog,
                    crate::stand_ins(&flight_rules(None)),
                )
                .expect("random mission assembles");
                let player = runtime.mission.player_star();
                for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
                    for (record, objective) in spec.objectives.iter().enumerate() {
                        let Some(quantifier) = mercs_sim::targets::quantifier(objective.kind_mask)
                        else {
                            continue;
                        };
                        records += 1;
                        let empty = runtime
                            .bound
                            .get(star)
                            .and_then(|b| b.get(record))
                            .is_none_or(|b| b.is_empty());
                        if !empty {
                            continue;
                        }
                        unbound += 1;
                        let mandatory =
                            objective.requirement == mercs_sim::mission::Requirement::Mandatory;
                        println!(
                            "random {year}/{seed}: group {} record {record} kind {:#x} {} {} bound nothing",
                            spec.group_index,
                            objective.kind_mask,
                            if mandatory { "M" } else { "O/N" },
                            if player == Some(star) {
                                "player's"
                            } else {
                                "other"
                            },
                        );
                        assert!(
                            !(mandatory
                                && player == Some(star)
                                && quantifier == mercs_sim::targets::Quantifier::NoneMayPass),
                            "random_contracts_bind_their_records: {year}/{seed}: a mandatory protect of the player's that bound nothing"
                        );
                    }
                }
            }
        }
        println!(
            "random contracts: {records} records that ask their targets, {unbound} bound nothing"
        );
    }
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let base = assembly::bwd_resources(archive.bytes());
    for year in [3044, 3046, 3048, 3050, 3054] {
        for seed in [1, 10000, 32202, 65000, 7654321] {
            let generated =
                mercs_campaign::random_contract::generate("RAN1CAM1", year, seed, &archive)
                    .unwrap();
            let mut resources = base.clone();
            resources.extend(generated.resources.clone());
            let closure = assembly::closure_of(&resources, "ran1scn1");
            let groups = mercs_assets::groups::assemble(&closure, |_| None);
            let (_, report) = assembly::assemble(
                archive.bytes(),
                &closure,
                &groups,
                &catalog,
                crate::stand_ins(&flight_rules(None)),
            )
            .expect("random mission assembles");
            assert!(report.tables_clean, "{report:?}");
            assert_eq!(report.unplaced, 0, "{report:?}");
            assert_eq!(report.refused, 0, "{report:?}");
            assert!((2..=7).contains(&report.actors_live), "{report:?}");
            assert!(report.bound_handles > 0, "{report:?}");
            assert!(!report.statics.is_empty(), "{report:?}");
            println!(
                "random {year}/{seed}: {} actors, {} statics, {} objective bindings",
                report.actors_live,
                report.statics.len(),
                report.bound_handles
            );
        }
    }
}

/// What one scripted mcc1 flight saw (G13's follow-up).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mcc1Seen {
    ended: Option<(i32, mercs_sim::mission::Status)>,
    /// When the rebel command (`mcc1tan1`) died, if it did.
    command_lost: Option<i32>,
    /// When the two raiders at the start (groups 4 and 5) first had a
    /// quarry, if they did.
    raiders_engaged: Option<i32>,
}

/// **mcc1scn1 flown by a script under a preset's rules and an unbound
/// rule** (G13's follow-up): built as a replay builds it (`build_mission`,
/// so the preset's every rule reaches the runtime), then driven tick by tick.
/// `meet` makes the meeting at Nav Alpha and Beta first; `defend` flies as
/// the owner flew his stage 10 flights: the two raiders beside the start
/// destroyed at 400 ticks (he killed them at 10 s and 26 s), and the
/// Jenner that hunts the rebel command (the player's optional record 21)
/// destroyed once its hunt begins (he killed it at 141 s and 199 s). The two
/// enemy Mechs (records 8 and 9) die after the meeting, or at 400 ticks
/// without it, and the player stands on Nav Delta once it is asked for; his
/// sections are kept whole.
fn fly_mcc1(
    bytes: &[u8],
    preset: mercs_campaign::ruleset::Ruleset,
    unbound: mercs_campaign::ruleset::UnboundTargets,
    meet: bool,
    defend: bool,
) -> Mcc1Seen {
    use mercs_sim::mission::Status;
    use mercs_sim::movement::Vector3;
    let mut ruleset = preset;
    ruleset.rules.unbound_targets = unbound;
    let header = crate::flight_record::Header {
        version: crate::flight_record::FORMAT_VERSION,
        archive_bytes: bytes.len() as u64,
        arguments: vec![
            "mcc1scn1".to_owned(),
            "--mech".to_owned(),
            "catapult".to_owned(),
        ],
        requested_mech: Some("catapult".to_owned()),
        launch: None,
        ruleset: crate::flight_record::to_hex(&save::encode_ruleset(&ruleset)),
        speech: false,
        path_fly_on: Some(80_000.0),
        autopilot_throttles_up: true,
        remade_sheets: Vec::new(),
        relief_recipe: None,
        relief_features: None,
        follow_relief: false,
        roof_tiers: None,
        addons: None,
    };
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let flight = crate::flight_record::Flight::new(header);
    let sound = crate::audio::SoundHost::null(bytes);
    let mut built = crate::replay_mission(bytes, &path, flight, sound).expect("mcc1 builds");
    built.client.flight_playback = None;
    let runtime = &mut built.client.runtime;
    let star = runtime.mission.player_star().expect("a player's star");
    let group9 = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == 9)
        .expect("group 9");
    let target_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime, record: usize| {
        let handle = *runtime.bound.get(star)?.get(record)?.handles().first()?;
        runtime.world.position(handle)
    };
    let destroy = |runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
                   hit: &dyn Fn(usize, u8) -> bool| {
        let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
        for slot in 0..runtime.ai.len() {
            if hit(runtime.ai[slot].actor_index, runtime.ai[slot].group) {
                runtime.ai[slot].mech.sections[centre].internal = 0.0;
            }
        }
    };
    let bound_to = |runtime: &mercs_sim::mission_runtime::MissionRuntime, record: usize| {
        let handles: Vec<_> = runtime.bound[star][record].handles().to_vec();
        let owners: Vec<usize> = (0..runtime.actor_handles.len())
            .filter(|&i| runtime.actor_handles[i].is_some_and(|h| handles.contains(&h)))
            .collect();
        owners
    };
    let (enemies_a, enemies_b, hunter_index) = (
        bound_to(runtime, 8),
        bound_to(runtime, 9),
        bound_to(runtime, 21),
    );
    let command = runtime
        .ai
        .iter()
        .position(|a| a.group == 3)
        .expect("the rebel command");
    let whole = runtime.pilots[0].mech.sections;
    let input = mercs_sim::mech::MechInput::default();
    let mut seen = Mcc1Seen {
        ended: None,
        command_lost: None,
        raiders_engaged: None,
    };
    let (mut alpha, mut beta, mut killed, mut raiders, mut hunter) =
        (false, false, false, false, false);
    let state = |runtime: &mercs_sim::mission_runtime::MissionRuntime, record: usize| {
        runtime.mission.objectives[star][record].status
    };
    for tick in 0..60_000 {
        let place = if meet && !alpha {
            Some(4)
        } else if meet && !beta {
            Some(5)
        } else if state(runtime, 15) == Status::Active {
            Some(15)
        } else {
            None
        };
        if let Some(record) = place
            && tick % 60 == 0
            && let Some(at) = target_of(runtime, record)
        {
            let y = runtime.support.height_below(at.x, at.z, at.y + 100_000.0);
            runtime.pilots[0].mech.position = Vector3 {
                x: at.x,
                y,
                z: at.z,
            };
            runtime.pilots[0].mech.integrated_position = runtime.pilots[0].mech.position;
            runtime.pilots[0].mech.motion_x.velocity = 0.0;
            runtime.pilots[0].mech.motion_z.velocity = 0.0;
        }
        if defend && !raiders && tick > 400 {
            destroy(runtime, &|_, group| group == 4 || group == 5);
            raiders = true;
        }
        if !killed && (!meet || beta) && tick > 400 {
            let both: Vec<usize> = enemies_a.iter().chain(&enemies_b).copied().collect();
            destroy(runtime, &|index, _| both.contains(&index));
            killed = true;
        }
        if defend && !hunter && runtime.mission.objectives[group9][1].status == Status::Active {
            destroy(runtime, &|index, _| hunter_index.contains(&index));
            hunter = true;
        }
        runtime.step(&input);
        runtime.pilots[0].mech.sections = whole;
        alpha |= state(runtime, 4) == Status::Succeeded;
        beta |= state(runtime, 5) == Status::Succeeded;
        if seen.raiders_engaged.is_none()
            && runtime
                .ai
                .iter()
                .any(|a| (a.group == 4 || a.group == 5) && a.manoeuvre.target.is_some())
        {
            seen.raiders_engaged = Some(runtime.tick);
        }
        if seen.command_lost.is_none() && runtime.ai[command].mech.destroyed {
            seen.command_lost = Some(runtime.tick);
        }
        if seen.ended.is_none() && runtime.mission.stars[star].status.is_terminal() {
            seen.ended = Some((runtime.tick, runtime.mission.stars[star].status));
            break;
        }
    }
    seen
}

/// **mcc1 is won both ways, in both presets, under the recovery** (G13's
/// follow-up; the owner's Q3 of stage 10: it ends with the optional
/// objectives skipped and with them made). Under `RULE` 61 the two raiders
/// beside the start (groups 4 and 5) are given their attack from the first
/// tick, as both builds give it (their first order, `mcc1are6`, binds
/// nothing and succeeds at once); before, they stood idle 35 s until it
/// timed out. A pilot who flies as the owner flew (the raiders and the
/// Jenner hunting the rebel command destroyed) wins in all twelve runs. The
/// script that leaves the Jenner alone is printed beside it: whether the
/// command reaches Nav Delta before the Jenner catches it is a race the
/// table leaves to the pilot.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn mcc1_is_won_both_ways_in_both_presets_under_the_recovery() {
    use mercs_campaign::ruleset::{Ruleset, UnboundTargets};
    use mercs_sim::mission::Status;
    let archive = archive();
    let bytes = archive.bytes();
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        for meet in [false, true] {
            for unbound in [
                UnboundTargets::Pending,
                UnboundTargets::Recovered,
                UnboundTargets::Corrected,
            ] {
                for defend in [true, false] {
                    let seen = fly_mcc1(bytes, preset, unbound, meet, defend);
                    println!(
                        "mcc1 {name} {} {unbound:?} {}: {seen:?}",
                        if meet {
                            "meeting made"
                        } else {
                            "meeting skipped"
                        },
                        if defend {
                            "as he flew"
                        } else {
                            "the Jenner left alone"
                        },
                    );
                    if defend {
                        assert!(
                            matches!(seen.ended, Some((_, Status::Succeeded))),
                            "mcc1 {name} meet {meet} {unbound:?}: {seen:?}"
                        );
                    }
                }
            }
        }
    }
}

/// **A random contract stands on its planet's ground** under the relief rule
/// (ADR 0048, G1b's planet rows): its scene has no floor row, so the class
/// is the `random:<env>plt1` row of the one planet its closure includes, and
/// the relief goes under it. The controls: without the closure there is no
/// floor, and with the rule off nothing goes under it.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn random_contract_relief_takes_its_planet_s_floor() {
    use mercs_app::relief_install::{NoRelief, install, install_in};
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let base = assembly::bwd_resources(archive.bytes());
    let mut planets = std::collections::BTreeSet::new();
    for year in [3044, 3046, 3048, 3050, 3054] {
        for seed in [1, 10000, 32202, 65000, 7654321] {
            let generated =
                mercs_campaign::random_contract::generate("RAN1CAM1", year, seed, &archive)
                    .unwrap();
            let mut resources = base.clone();
            resources.extend(generated.resources.clone());
            let closure = assembly::closure_of(&resources, "ran1scn1");
            let planet: Vec<String> = closure
                .iter()
                .map(|(name, _)| name.to_ascii_lowercase())
                .filter(|name| name.ends_with("plt1"))
                .collect();
            assert_eq!(planet.len(), 1, "{year}/{seed}: {planet:?}");
            let row = format!("random:{}", planet[0]);
            let names = || closure.iter().map(|(name, _)| name.as_str());
            for rule in [false, true] {
                let groups = mercs_assets::groups::assemble(&closure, |_| None);
                let mut stand_ins = crate::stand_ins(&flight_rules(None));
                stand_ins.ground_relief = rule;
                let (mut runtime, report) =
                    assembly::assemble(archive.bytes(), &closure, &groups, &catalog, stand_ins)
                        .expect("random mission assembles");
                let world = mercs_app::world::assemble(archive.bytes(), &closure);
                world.install(&mut runtime, &report.statics);
                if rule {
                    assert_eq!(
                        install(&world, &mut runtime, "ran1scn1", 1.0).unwrap_err(),
                        NoRelief::NoFloor,
                        "the contract's scene has no row of its own"
                    );
                    let installed = install_in(&world, &mut runtime, "ran1scn1", names(), 1.0)
                        .expect("the relief goes under a random contract");
                    assert_eq!(installed.floor, row, "{year}/{seed}");
                    assert!(installed.amplitude > 0.0, "{installed}");
                    println!("random {year}/{seed}: {installed}");
                } else {
                    assert_eq!(
                        install_in(&world, &mut runtime, "ran1scn1", names(), 1.0).unwrap_err(),
                        NoRelief::RuleOff
                    );
                }
            }
            planets.insert(row);
        }
    }
    assert!(
        planets.len() > 1,
        "the seeds reach one planet only: {planets:?}"
    );
}

/// **Recipe 4 holds the arenas and the station flat** (T5, the owner's
/// terrain census decision 3): under the relief rule, `sol5scn1`,
/// `sol6scn1` and `spa1scn1`, the three of the nine with a floor that took
/// relief, get none under recipe 4 and say why, while recipe 3, which a
/// recording made before keeps, still puts its relief under them. A map
/// with relief keeps it under recipe 4 (the control).
#[test]
#[ignore = "needs original MW2.PRJ"]
fn recipe_4_holds_the_arenas_and_the_station_flat() {
    use mercs_app::relief_install::{NoRelief, Recipe, install_sharing_under};
    let archive = archive();
    let resources = assembly::bwd_resources(archive.bytes());
    for (scene, flat) in [
        ("sol5scn1", true),
        ("sol6scn1", true),
        ("spa1scn1", true),
        ("sig2scn1", false),
    ] {
        let closure = assembly::closure_of(&resources, scene);
        for recipe in [Recipe::V3, Recipe::V4] {
            let groups = mercs_assets::groups::assemble(&closure, |_| None);
            let mut stand_ins = crate::stand_ins(&flight_rules(None));
            stand_ins.ground_relief = true;
            let (mut runtime, report) =
                assembly::assemble(archive.bytes(), &closure, &groups, &catalog, stand_ins)
                    .expect("the mission assembles");
            let world = mercs_app::world::assemble(archive.bytes(), &closure);
            world.install(&mut runtime, &report.statics);
            let names = closure.iter().map(|(name, _)| name.as_str());
            let installed = install_sharing_under(&world, &mut runtime, scene, names, 20.0, recipe);
            let held = flat && recipe == Recipe::V4;
            match &installed {
                Err(why @ NoRelief::HeldFlat { .. }) if held => {
                    assert_eq!(why.recipe(), Some(Recipe::V4));
                    println!("{scene}, recipe 4: relief: none under {scene}: {why}");
                }
                Ok((report, _)) if !held => {
                    assert!(report.amplitude > 0.0, "{scene}: {report}");
                    println!("{scene}, recipe {}: {report}", recipe.version());
                }
                other => panic!(
                    "{scene} under recipe {}: {:?} (held flat expected: {held})",
                    recipe.version(),
                    other.as_ref().map(|(report, _)| report.to_string())
                ),
            }
        }
    }
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn random_contract_owner_seed_keeps_alpha_and_collision_in_the_objective_cell() {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let generated =
        mercs_campaign::random_contract::generate("RAN1CAM1", 3044, 32202, &archive).unwrap();
    if let Ok(path) = std::env::var("MERCS_RANDOM_SAVE") {
        let saved = save::decode(&std::fs::read(path).unwrap()).unwrap();
        let contract = saved.contract.unwrap();
        assert!(
            contract
                .generated
                .iter()
                .chain(contract.offers.iter().filter_map(|o| o.generated.as_ref()))
                .any(|snapshot| *snapshot == generated),
            "the owner's snapshot must match the tested resource bytes"
        );
    }
    let mut resources = assembly::bwd_resources(archive.bytes());
    resources.extend(generated.resources);
    let closure = assembly::closure_of(&resources, "ran1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(
        archive.bytes(),
        &closure,
        &groups,
        &catalog,
        crate::stand_ins(&flight_rules(None)),
    )
    .unwrap();
    let world = mercs_app::world::assemble(archive.bytes(), &closure);
    world.install(&mut runtime, &report.statics);
    use mercs_sim::movement::Vector3;
    let alpha = runtime
        .world
        .markers
        .iter()
        .find(|m| m.name.starts_with(b"Nav Alpha"))
        .unwrap();
    assert_eq!(
        alpha.position,
        Vector3 {
            x: -89500.,
            y: 0.,
            z: 89500.
        }
    );
    assert_eq!(
        runtime.ai[0].mech.position,
        Vector3 {
            x: -52000.,
            y: 0.,
            z: 52000.
        },
        "enemy spawn must take its translated start marker too"
    );
    // Independent expectations from the saved world's five BLKX cells. These
    // ranges catch terrain stacked at the origin even if drawing and collisions agree.
    for (name, x, z) in [
        ("MIS8ARE1", -89500., 89500.),
        ("CITY2", 6500., 89500.),
        ("MESA1", -89500., -6500.),
        ("BLACK4", -89500., -102500.),
        ("BLACK1", 6500., -102500.),
    ] {
        let mut count = 0;
        for (key, range) in &world.placement_faces {
            if key.0 != name {
                continue;
            }
            for face in &world.faces[range.clone()] {
                for v in &face.positions[..face.corners] {
                    assert!(
                        (v.x - x).abs() <= 36000. && (v.z - z).abs() <= 36000.,
                        "{name} vertex {v:?} escaped its packed cell"
                    );
                    count += 1;
                }
            }
        }
        assert!(count > 0, "{name} must have visible geometry");
        for (key, collider) in world.scenery_keys.iter().zip(&world.scenery) {
            if key.0 != name {
                continue;
            }
            assert!((collider.min.x - x).abs() <= 36000. && (collider.max.x - x).abs() <= 36000.);
            assert!((collider.min.z - z).abs() <= 36000. && (collider.max.z - z).abs() <= 36000.);
        }
    }
    // Fire actual projectiles from accessible sight lines into each
    // live objective building. Do not mark objectives complete in this test.
    let objectives: Vec<_> = report
        .statics
        .iter()
        .filter(|s| s.resource == "MIS8ARE1" && s.hit_points > 0)
        .collect();
    assert_eq!(objectives.len(), 7);
    for placed in objectives {
        // Each sight-line check starts in the intact world; flying wreck debris
        // from the previous shot is a different collision scene.
        let (mut runtime, _) = assembly::assemble(
            archive.bytes(),
            &closure,
            &groups,
            &catalog,
            crate::stand_ins(&flight_rules(None)),
        )
        .unwrap();
        world.install(&mut runtime, &report.statics);
        let key = (placed.resource.clone(), placed.placement_key);
        let origin = world.placement_origins[&key];
        let contact = runtime.world.position(placed.handle).unwrap();
        assert_eq!([contact.x, contact.y, contact.z], origin);
        shoot_random_structure(&mut runtime, &world, placed);
    }
}

fn shoot_random_structure(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    world: &mercs_app::world::MissionWorld,
    placed: &assembly::PlacedStatic,
) {
    use mercs_sim::{movement::Vector3, projectiles, sensors::ContactFlags};
    let key = (placed.resource.clone(), placed.placement_key);
    let index = world.scenery_keys.iter().position(|k| *k == key).unwrap();
    let collider = runtime.scenery[index];
    // Aim at each face's centroid, or at the box's centre for a collider that
    // is a box and nothing finer.
    let aims: Vec<Vector3> = match collider.polygons {
        Some(mesh) => runtime.scenery_polygons
            [mesh.start as usize..(mesh.start + mesh.count) as usize]
            .iter()
            .map(|triangle| Vector3 {
                x: triangle.iter().map(|v| v.x).sum::<f32>() / 3.,
                y: triangle.iter().map(|v| v.y).sum::<f32>() / 3.,
                z: triangle.iter().map(|v| v.z).sum::<f32>() / 3.,
            })
            .collect(),
        None => vec![Vector3 {
            x: f32::midpoint(collider.min.x, collider.max.x),
            y: f32::midpoint(collider.min.y, collider.max.y),
            z: f32::midpoint(collider.min.z, collider.max.z),
        }],
    };
    let (from, to) = aims
        .into_iter()
        .find_map(|to| {
            [
                Vector3 {
                    x: collider.min.x - 2500.,
                    y: 800.,
                    z: to.z,
                },
                Vector3 {
                    x: collider.max.x + 2500.,
                    y: 800.,
                    z: to.z,
                },
                Vector3 {
                    z: collider.min.z - 2500.,
                    y: 800.,
                    x: to.x,
                },
                Vector3 {
                    z: collider.max.z + 2500.,
                    y: 800.,
                    x: to.x,
                },
            ]
            .into_iter()
            .find_map(|from| {
                // Extend a little beyond the face to avoid an endpoint rounding miss.
                let beyond = Vector3 {
                    x: to.x + (to.x - from.x) * 0.01,
                    y: to.y + (to.y - from.y) * 0.01,
                    z: to.z + (to.z - from.z) * 0.01,
                };
                let nearest = runtime
                    .scenery
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !runtime.scenery_removed.contains(i))
                    .filter_map(|(i, c)| {
                        projectiles::segment_hit(from, beyond, c, &runtime.scenery_polygons)
                            .map(|h| (i, h.distance))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                nearest.filter(|(i, _)| *i == index).map(|_| (from, beyond))
            })
        })
        .expect("each chemical plant must have an unobstructed firing line from Mech height");
    let hit_points = |runtime: &mercs_sim::mission_runtime::MissionRuntime| {
        runtime
            .world
            .statics
            .get(i32::from(placed.handle.slot()))
            .map(|s| s.hit_points)
    };
    let before = hit_points(runtime);
    let removed_before = runtime.scenery_removed.len();
    // Every Mech within 20 m of the shot line, the player's included, for a
    // failure to name what the round met instead.
    let near_line = |p: Vector3| {
        let (dx, dz) = (to.x - from.x, to.z - from.z);
        let t = (((p.x - from.x) * dx + (p.z - from.z) * dz) / (dx * dx + dz * dz)).clamp(0., 1.);
        ((from.x + dx * t - p.x).powi(2) + (from.z + dz * t - p.z).powi(2)).sqrt()
    };
    let mut blockers: Vec<String> = runtime
        .ai
        .iter()
        .filter(|a| near_line(a.mech.position) < 2000.)
        .map(|a| {
            format!(
                "actor {} at {:.0}",
                a.actor_index,
                near_line(a.mech.position)
            )
        })
        .collect();
    if near_line(runtime.pilots[0].mech.position) < 2000. {
        blockers.push(format!(
            "player at {:.0}",
            near_line(runtime.pilots[0].mech.position)
        ));
    }
    for (slot, actor) in runtime.world.actors.iter().enumerate() {
        if near_line(actor.position) < 4000. {
            blockers.push(format!(
                "world actor {slot} at {:.0}, present {}, flags {:?}",
                near_line(actor.position),
                actor.present,
                actor.flags
            ));
        }
    }
    for (slot, object) in runtime.world.statics.iter().enumerate() {
        if slot != usize::from(placed.handle.slot()) && near_line(object.position) < 4000. {
            blockers.push(format!(
                "static {slot} at {:.0}, hp {}, extent {}, flags {:?}",
                near_line(object.position),
                object.hit_points,
                object.extent,
                object.flags
            ));
        }
    }
    // Up to six rounds, as a player keeps firing: a round can stop on a part
    // thrown by an earlier wreck, which is occlusion and not a fault. The
    // scenery check above does not see thrown parts.
    let (mut impacts, mut ground, mut scenery, mut parts) = (0, 0, 0, 0);
    for _ in 0..6 {
        if runtime
            .world
            .flags(placed.handle)
            .is_some_and(|f| f.contains(ContactFlags::DESTRUCTION_B))
        {
            break;
        }
        runtime.projectiles.spawn(projectiles::Spawn {
            position: from,
            velocity: Vector3 {
                x: (to.x - from.x) / 10.,
                y: (to.y - from.y) / 10.,
                z: (to.z - from.z) / 10.,
            },
            acceleration: Vector3::default(),
            damage: 1000.,
            heat_payload: 0.,
            source: runtime.player_shot_source(),
            impact_effect: -1,
            lifetime_ticks: 200,
            cadence_remainder: 0,
            weapon_type: 0,
            streak: false,
            carries_light: false,
            target: None,
        });
        for _ in 0..15 {
            let report = runtime.step(&mercs_sim::mech::MechInput::default());
            impacts += report.impacts;
            ground += report.ground_impacts;
            scenery += report.scenery_impacts;
            parts += report.parts_shot;
        }
    }
    assert!(
        runtime
            .world
            .flags(placed.handle)
            .unwrap()
            .contains(ContactFlags::DESTRUCTION_B),
        "a real projectile must destroy {} {}: hit points {before:?} -> {:?}, \
         scenery removed {removed_before} -> {}, flags {:?}, near the line {blockers:?}, \
         impacts {impacts} (ground {ground}, scenery {scenery}, thrown parts {parts}), \
         from {from:?} to {to:?}",
        placed.resource,
        placed.placement_key,
        hit_points(runtime),
        runtime.scenery_removed.len(),
        runtime.world.flags(placed.handle)
    );
    assert!(runtime.scenery_removed.contains(&index));
}

/// The first seed of each of the twenty classes the generator can produce,
/// from an exhaustive census of the 32,768 seeds an offer can carry: every
/// seed generates, and each falls into one mission type, one scenario family
/// and one or two objective areas. The template is decided by the seed alone;
/// the year chooses only the opposition.
const RANDOM_CLASSES: [(&str, u32); 20] = [
    ("destroy mis8 x1", 1),
    ("destroy mis8 x2", 0),
    ("destroy mis4 x1", 10),
    ("destroy mis4 x2", 2),
    ("destroy mis1 x1", 9),
    ("destroy mis1 x2", 6),
    ("defend mis2 x1", 3335),
    ("defend mis2 x2", 3334),
    ("defend mis5 x1", 3340),
    ("defend mis5 x2", 3338),
    ("defend mis9 x1", 3336),
    ("defend mis9 x2", 3339),
    ("recon mis0 x1", 6685),
    ("recon mis0 x2", 6679),
    ("recon mis3 x1", 6684),
    ("recon mis3 x2", 6683),
    ("recon mis6 x1", 6687),
    ("recon mis6 x2", 6690),
    ("recon mis7 x1", 6678),
    ("recon mis7 x2", 6680),
];

/// Fire real projectiles at an actor until it is destroyed, from 30 m away at
/// three heights, so a vehicle and a Mech are both met.
fn shoot_random_actor(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    handle: mercs_sim::ai::TargetHandle,
) -> bool {
    use mercs_sim::{movement::Vector3, projectiles};
    let destroyed = |runtime: &mercs_sim::mission_runtime::MissionRuntime| {
        runtime
            .world
            .flags(handle)
            .is_none_or(mercs_sim::objectives::is_destroyed)
    };
    for shot in 0..60 {
        if destroyed(runtime) {
            return true;
        }
        let at = runtime.world.position(handle).unwrap();
        let to = Vector3 {
            y: at.y + [600., 250., 1000.][shot % 3],
            ..at
        };
        let from = Vector3 {
            x: to.x + 3000.,
            ..to
        };
        runtime.projectiles.spawn(projectiles::Spawn {
            position: from,
            velocity: Vector3 {
                x: (to.x - from.x) / 8.,
                y: 0.,
                z: 0.,
            },
            acceleration: Vector3::default(),
            damage: 1000.,
            heat_payload: 0.,
            source: runtime.player_shot_source(),
            impact_effect: -1,
            lifetime_ticks: 30,
            cadence_remainder: 0,
            weapon_type: 0,
            streak: false,
            carries_light: false,
            target: None,
        });
        for _ in 0..12 {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
    }
    destroyed(runtime)
}

/// **Play a generated mission the way a player would, and report how far it
/// got.** Each round the player fights (every live hostile actor, by
/// projectile), follows the active navigation objectives, destroys what a
/// visible destroy objective names, and scouts what a visible discovery
/// objective names through the ordinary lock and inspect path, with no
/// validator bypass. Hidden objectives are never acted on, so a
/// reconnaissance mission's "do not destroy" conditions stay armed. Once no
/// visible objective is active the player returns to Nav Omega.
///
/// A generated mission as the driver left it.
struct Played {
    status: mercs_sim::mission::Status,
    over: bool,
    log: Vec<String>,
    runtime: mercs_sim::mission_runtime::MissionRuntime,
    closure: Vec<(String, Vec<u8>)>,
}

/// With a `launch`, the career's Mechs replace and join the scene's as a
/// campaign flight does.
fn play_random_contract(
    archive: &Archive,
    base: &std::collections::BTreeMap<String, Vec<u8>>,
    generated: &mercs_campaign::random_contract::Generated,
    launch: Option<&mercs_campaign::career::Launch>,
    act: bool,
) -> Played {
    use mercs_sim::ai::{ActorAllegiance, TargetFamily};
    use mercs_sim::mission::{Status, kind};
    use mercs_sim::movement::Vector3;
    let mut resources = base.clone();
    resources.extend(generated.resources.clone());
    let closure = assembly::closure_of(&resources, "ran1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let mut settings = crate::stand_ins(&flight_rules(launch));
    settings.place_player_at_spawn = true;
    let (mut runtime, mut report) =
        assembly::assemble(archive.bytes(), &closure, &groups, &catalog, settings).unwrap();
    if let Some(launch) = launch {
        apply_launch(
            &mut runtime,
            &mut report,
            archive.bytes(),
            launch,
            settings.durability_scale,
        );
    }
    let world = mercs_app::world::assemble(archive.bytes(), &closure);
    world.install(&mut runtime, &report.statics);
    let star = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == i32::from(report.player_group))
        .unwrap();
    let mut log = Vec::new();
    let step = |runtime: &mut mercs_sim::mission_runtime::MissionRuntime, ticks: usize| {
        for _ in 0..ticks {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
    };
    // Power up before anything else, as a player waits for the reactor.
    step(&mut runtime, 1600);
    for round in 0..40 {
        if runtime.mission.stars[star].status.is_terminal() {
            log.push(format!(
                "r{round} star {:?}",
                runtime.mission.stars[star].status
            ));
            break;
        }
        // Fight.
        let hostiles: Vec<_> = if !act {
            Vec::new()
        } else {
            runtime
                .world
                .actors
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.present
                        && a.allegiance == Some(ActorAllegiance::Opposing)
                        && !mercs_sim::objectives::is_destroyed(a.flags)
                })
                .map(|(slot, _)| mercs_sim::ai::TargetHandle::new(TargetFamily::Actor, slot as u8))
                .collect()
        };
        for handle in hostiles {
            let killed = shoot_random_actor(&mut runtime, handle);
            log.push(format!("r{round} kill actor {:#06x}: {killed}", handle.0));
        }
        let objectives = runtime.mission.spec.stars[star].objectives.clone();
        let mut acted = false;
        for (index, objective) in objectives.iter().enumerate() {
            if !act || runtime.mission.objectives[star][index].status != Status::Active {
                continue;
            }
            let handles = runtime.bound[star][index].handles().to_vec();
            let mask = objective.kind_mask;
            if mask & kind::REACH_TARGET != 0 {
                for handle in handles
                    .iter()
                    .filter(|h| h.family() == Some(TargetFamily::NavigationMarker))
                {
                    let at = runtime.world.position(*handle).unwrap();
                    runtime.pilots[0].mech.position = at;
                    step(&mut runtime, 60);
                    log.push(format!("r{round} reach {index}"));
                    acted = true;
                }
            } else if !objective.visible {
                continue;
            } else if mask & kind::ALL_TARGETS_PASS != 0 {
                for handle in handles {
                    if runtime
                        .world
                        .flags(handle)
                        .is_none_or(mercs_sim::objectives::is_destroyed)
                    {
                        continue;
                    }
                    match handle.family() {
                        Some(TargetFamily::StaticWorldObject) => {
                            let placed = report
                                .statics
                                .iter()
                                .find(|s| s.handle == handle)
                                .unwrap()
                                .clone();
                            let key = (placed.resource.clone(), placed.placement_key);
                            if !world.scenery_keys.contains(&key) {
                                log.push(format!(
                                    "r{round} destroy {index} {:#06x}: {} {} has no collider \
                                     and cannot be shot",
                                    handle.0, placed.resource, placed.placement_key
                                ));
                                continue;
                            }
                            step(&mut runtime, 1500);
                            shoot_random_structure(&mut runtime, &world, &placed);
                        }
                        Some(TargetFamily::Actor) => {
                            shoot_random_actor(&mut runtime, handle);
                        }
                        _ => {}
                    }
                    log.push(format!("r{round} destroy {index} {:#06x}", handle.0));
                    acted = true;
                }
            } else if mask & kind::TARGETS_DISCOVERED != 0 {
                for handle in handles {
                    let at = runtime.world.position(handle).unwrap();
                    runtime.pilots[0].mech.position = Vector3 {
                        x: at.x - 12_000.,
                        ..at
                    };
                    step(&mut runtime, 30);
                    // What *target at reticle* leaves behind with the building
                    // under the crosshair: the lock, and the latch it sets on
                    // every press. These targets author no eligibility bit, so
                    // the cycle keys, which clear the latch, walk past them.
                    runtime.pilots[0].restriction_bypass = true;
                    runtime.pilots[0].lock = Some(handle);
                    runtime.request_inspect(0);
                    step(&mut runtime, 1);
                    log.push(format!(
                        "r{round} inspect {index} {:#06x}: {:?}, lock held {}, discovered {:?}, \
                         flags {:?}",
                        handle.0,
                        runtime.pilots[0].acquisition_result,
                        runtime.pilots[0].lock == Some(handle),
                        runtime.world.discovered_by(handle),
                        runtime.world.flags(handle),
                    ));
                    acted = true;
                }
            }
        }
        step(&mut runtime, 400);
        let visible_active = objectives.iter().enumerate().any(|(index, o)| {
            o.visible && runtime.mission.objectives[star][index].status == Status::Active
        });
        if !acted && !visible_active {
            let omega = runtime
                .world
                .markers
                .iter()
                .find(|m| m.name.starts_with(b"Nav Omega"))
                .map(|m| m.position);
            if let Some(omega) = omega {
                runtime.pilots[0].mech.position = omega;
                log.push(format!("r{round} return to Omega"));
            }
            step(&mut runtime, 600);
        }
    }
    // Let the mission-end sequencer run its course.
    step(&mut runtime, 1200);
    let statuses: Vec<String> = runtime.mission.objectives[star]
        .iter()
        .enumerate()
        .map(|(index, o)| format!("{index}:{:?}", o.status))
        .collect();
    log.push(format!("objectives {}", statuses.join(" ")));
    Played {
        status: runtime.mission.stars[star].status,
        over: runtime.mission_over(),
        log,
        runtime,
        closure,
    }
}

fn generate_random(
    archive: &Archive,
    year: i32,
    seed: u32,
) -> mercs_campaign::random_contract::Generated {
    mercs_campaign::random_contract::generate("RAN1CAM1", year, seed, archive).unwrap()
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn random_contract_every_class_plays_to_the_return() {
    // random_contract_no_class_succeeds_without_the_player
    // **The control**: the same driver with the player doing nothing but
    // walking to Omega completes no class, so a pass above is the player's
    // actions and not a mission that succeeds on its own.
    {
        let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
        let archive = archive()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let base = assembly::bwd_resources(archive.bytes());
        for (class, seed) in RANDOM_CLASSES {
            let generated = generate_random(&archive, 3044, seed);
            let played = play_random_contract(&archive, &base, &generated, None, false);
            println!("{class} 3044/{seed} idle: {:?}", played.status);
            assert_ne!(
                played.status,
                mercs_sim::mission::Status::Succeeded,
                "random_contract_no_class_succeeds_without_the_player: {class}: {:#?}",
                played.log
            );
        }
    }
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let base = assembly::bwd_resources(archive.bytes());
    let mut failures = Vec::new();
    for year in [3044, 3054] {
        for (class, seed) in RANDOM_CLASSES {
            let played = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let generated = generate_random(&archive, year, seed);
                let played = play_random_contract(&archive, &base, &generated, None, true);
                (played.status, played.over, played.log)
            }));
            let Ok((status, over, log)) = played else {
                println!("{class} {year}/{seed}: the driver panicked");
                failures.push(format!("{class} {year}/{seed}: panicked"));
                continue;
            };
            println!("{class} {year}/{seed}: {status:?}, mission over {over}");
            if status != mercs_sim::mission::Status::Succeeded || !over {
                for line in &log {
                    println!("    {line}");
                }
                failures.push(format!("{class} {year}/{seed}: {status:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Every class through the whole campaign path**: the board's random offer
/// carries the class's seed; the board is saved and reloaded; the offer is
/// accepted and departed, and the departure save carries the same snapshot;
/// the launch flies the career's Mech through `apply_launch` and the driver
/// plays it to success; the client's own `mission_result` builds the result
/// the debrief settles; and the settled autosave reloads equal to the career
/// the shell holds, with the contract counted once.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn random_contract_every_class_settles_and_reloads() {
    use mercs_campaign::career::Mode;
    use mercs_shell::saves::AUTOSAVE;
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let base = assembly::bwd_resources(archive.bytes());
    for (class, seed) in RANDOM_CLASSES {
        let root =
            std::env::temp_dir().join(format!("mercs-random-settle-{}-{seed}", std::process::id()));
        let store = SaveStore::new(root);
        let mut shell = Shell::new(store.clone());
        shell.new_career();
        shell.form.mode = Mode::MercenaryCommander;
        shell.form.player_name = "Kell".into();
        shell.form.unit_name = "Settlement sweep".into();
        assert!(matches!(shell.found_company(&archive), Effect::Saved(_)));
        shell.finish_cinematic();

        let index = shell
            .contract
            .as_ref()
            .unwrap()
            .offers
            .iter()
            .position(|o| o.random)
            .expect("the starting board offers a random contract");
        let year = shell.contract.as_ref().unwrap().offers[index]
            .generated
            .as_ref()
            .unwrap()
            .year;
        let snapshot = generate_random(&archive, year, seed);
        shell.contract.as_mut().unwrap().offers[index].generated = Some(snapshot.clone());

        // 1. The board round-trips with the snapshot unchanged.
        let file = save::SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        );
        store.save("board", &file).unwrap();
        shell.install(store.load("board").unwrap());
        shell.prepare_random_offers(&archive);
        assert_eq!(
            shell.contract.as_ref().unwrap().offers[index].generated,
            Some(snapshot.clone()),
            "{class}: the board's reload"
        );

        // 2. Departure saves the same mission.
        shell.select_offer(index);
        shell.accept_offer(&archive);
        assert!(
            matches!(shell.depart(&archive), Effect::Saved(_)),
            "{class}: {:?}",
            shell.notice
        );
        let departed = store.load(AUTOSAVE).unwrap();
        assert_eq!(
            departed.contract.unwrap().generated,
            Some(snapshot.clone()),
            "{class}: the departure save"
        );
        shell.finish_takeoff();
        let Effect::Launch(launch) = shell.launch() else {
            panic!("{class}: {:?}", shell.notice)
        };
        assert_eq!(
            launch.generated,
            Some(snapshot.clone()),
            "{class}: the launch"
        );

        // 3. Fly it.
        let played = play_random_contract(&archive, &base, &snapshot, Some(&launch), true);
        assert_eq!(
            played.status,
            mercs_sim::mission::Status::Succeeded,
            "{class}: {:#?}",
            played.log
        );

        // 4. Return and settle.
        let result = mission_result(&played.runtime, false, &played.closure);
        assert_eq!(result.outcome_code, mercs_sim::result::OUTCOME_SUCCESS);
        // A played success earns objective pay: at least one succeeded
        // objective names a rate. Before the kind byte was read from `+0x2E`
        // none did, and a random contract paid its kill bonus alone.
        assert!(
            result
                .objectives
                .iter()
                .any(|o| o.succeeded && matches!(o.kind, 1 | 2 | 4)),
            "{class}: {:?}",
            result.objectives
        );
        let before = shell.career.clone().unwrap();
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            recovery: Vec::new(),
            result: result.clone(),
            handoff: CareerHandoff {
                status: mercs_shell::shell::PILOT_ALIVE,
                kills_first: u16::try_from(played.runtime.handoff_kills().0).unwrap(),
                kills_second: u16::try_from(played.runtime.handoff_kills().1).unwrap(),
            },
            damage: Vec::new(),
        });
        assert_eq!(
            shell.screen,
            mercs_shell::Screen::Debrief,
            "{class}: {:?}",
            shell.notice
        );
        assert!(
            matches!(shell.continue_from_debrief(&archive), Effect::Saved(_)),
            "{class}: {:?}",
            shell.notice
        );
        let after = shell.career.clone().unwrap();
        assert_eq!(
            after.records.contracts_completed,
            before.records.contracts_completed + 1,
            "{class}: counted once"
        );

        // 5. The settled career reloads as the shell holds it.
        let settled = store.load(AUTOSAVE).unwrap();
        assert_eq!(settled.career, after, "{class}: the settled autosave");
        println!(
            "{class} {year}/{seed}: {} objectives, {} succeeded, kills {}, balance {} -> {}",
            result.objectives.len(),
            result.objectives.iter().filter(|o| o.succeeded).count(),
            played.runtime.confirmed_kills(),
            before.balance,
            after.balance
        );
    }
}

/// **The result kind is the record's `+0x2E`, measured against the original's
/// own output.** `mw2msn.cfg` in the install tree is the result block the
/// original wrote for the last mission it flew; every archive record whose
/// description matches one of its objectives carries that objective's kind
/// at `+0x2E`, and the byte takes only the five kinds settlement handles.
/// The reading this replaced took the target-group word's high byte, which is
/// 255 or 0 on every record and paid no objective anywhere.
#[test]
#[ignore = "needs original MW2.PRJ and the installed mw2msn.cfg beside it"]
fn mission_result_kinds_match_the_installed_result_file() {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive();
    let block = std::fs::read(path.with_file_name("mw2msn.cfg")).unwrap();
    let installed = MissionResult::decode(&block).unwrap();
    let kinds: Vec<u8> = installed.objectives.iter().map(|o| o.kind).collect();
    assert_eq!(
        kinds,
        [2, 8, 1, 1],
        "the installed file, as the specification records it"
    );

    let mut matched = 0;
    let mut census = std::collections::BTreeMap::<u8, usize>::new();
    for (name, bytes) in assembly::bwd_resources(archive.bytes()) {
        for table in assembly::mission_tables(&[(name.clone(), bytes)]) {
            for record in &table.records {
                *census.entry(record.result_kind).or_default() += 1;
                for objective in &installed.objectives {
                    if record.description == objective.description {
                        assert_eq!(
                            record.result_kind, objective.kind,
                            "{name}: {:?}",
                            record.description
                        );
                        matched += 1;
                    }
                }
            }
        }
    }
    println!("{matched} matching records; +0x2E over the archive {census:?}");
    assert!(matched >= 4);
    assert!(census.keys().all(|kind| [0, 1, 2, 4, 8].contains(kind)));
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn random_contract_destroying_visible_plant_completes_alpha_then_return() {
    use mercs_sim::{mission::Status, movement::Vector3};
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let generated =
        mercs_campaign::random_contract::generate("RAN1CAM1", 3044, 32202, &archive).unwrap();
    let mut resources = assembly::bwd_resources(archive.bytes());
    resources.extend(generated.resources);
    let closure = assembly::closure_of(&resources, "ran1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let world = mercs_app::world::assemble(archive.bytes(), &closure);
    // Both orders destroy the parent before the two attached pipe sections.
    // They disappear with it: the player cannot shoot them afterwards.
    for order in [[1, 3, 7, 16, 19], [19, 16, 7, 3, 1]] {
        let (mut runtime, report) = assembly::assemble(
            archive.bytes(),
            &closure,
            &groups,
            &catalog,
            crate::stand_ins(&flight_rules(None)),
        )
        .unwrap();
        world.install(&mut runtime, &report.statics);
        runtime.pilots[0].mech.position = Vector3 {
            x: -89500.,
            y: 0.,
            z: 76500.,
        };
        for _ in 0..10 {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
        assert_eq!(runtime.mission.objectives[0][5].status, Status::Active);
        assert_eq!(runtime.bound[0][5].len(), 7);
        for (i, key) in order.into_iter().enumerate() {
            // Let the previous building's flying debris settle before aiming.
            for _ in 0..2200 {
                runtime.step(&mercs_sim::mech::MechInput::default());
            }
            let placed = report
                .statics
                .iter()
                .find(|s| s.resource == "MIS8ARE1" && s.placement_key == key)
                .unwrap();
            shoot_random_structure(&mut runtime, &world, placed);
            assert_eq!(
                runtime.mission.objectives[0][5].status,
                if i == 4 {
                    Status::Succeeded
                } else {
                    Status::Active
                },
                "Alpha after destroying root {key} in order {order:?}"
            );
        }
        for &handle in runtime.bound[0][5].handles() {
            assert!(mercs_sim::objectives::is_destroyed(
                runtime.world.flags(handle).unwrap()
            ));
        }
        assert_eq!(
            runtime.mission.stars[0].status,
            Status::Active,
            "return to Omega is still required"
        );
        let omega = runtime
            .world
            .markers
            .iter()
            .find(|m| m.name.starts_with(b"Nav Omega"))
            .unwrap()
            .position;
        runtime.pilots[0].mech.position = omega;
        for _ in 0..500 {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
        assert_eq!(runtime.mission.stars[0].status, Status::Succeeded);
        assert!(
            runtime.mission_over(),
            "normal mission-end sequencer finishes the flight"
        );
    }
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn campaign_launch_preserves_startup_and_first_landing_for_player_and_lance() {
    use mercs_sim::{
        mech::MechInput,
        movement::{PowerState, power},
    };
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let root = std::env::temp_dir().join(format!("mercs-spawn-regression-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.unit_name = "Spawn regression".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&archive);
    shell.finish_cinematic();
    stand_up_a_lance(&mut shell);
    // Two pilots with distinct stored blocks, so a transposition or a shared
    // default fails. The second carries negative slots, which the deploy chain
    // replaces from the default table, and a zero range, which it keeps and
    // the spawn conversion substitutes.
    let stored: [[i16; 8]; 2] = [
        [3, 500, 400, 300, 4, 1, 6, 2],
        [-1, 0, 250, -1, 2, 2, 3, 17],
    ];
    let deployed: [[i16; 8]; 2] = [
        [3, 500, 400, 300, 4, 1, 6, 2],
        [1, 0, 250, 400, 2, 2, 3, 17],
    ];
    {
        let career = shell.career.as_mut().unwrap();
        let mut wings = career.crew.iter_mut().filter(|p| !p.is_player);
        for attributes in stored {
            wings.next().unwrap().attributes = attributes;
        }
    }
    shell.select_offer(0);
    review_briefing(&mut shell, &archive);
    let Effect::Launch(launch) = shell.launch() else {
        panic!("career must launch");
    };
    assert_eq!(launch.lance.len(), 2);
    let seats: Vec<[i16; 8]> = launch.lance.iter().map(|seat| seat.attributes).collect();
    assert_eq!(seats, deployed, "the shell's deploy chain");
    let generated =
        mercs_campaign::random_contract::generate("RAN1CAM1", 3044, 32202, &archive).unwrap();
    let mut resources = assembly::bwd_resources(archive.bytes());
    resources.extend(generated.resources);
    for scene in ["ran1scn1", "iva5scn1", "med1scn1"] {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        for grace in [true, false] {
            let mut settings = crate::stand_ins(&flight_rules(None));
            settings.spawn_fall_is_harmless = grace;
            settings.place_player_at_spawn = true;
            let (mut runtime, mut report) =
                assembly::assemble(archive.bytes(), &closure, &groups, &catalog, settings).unwrap();
            let original_position = runtime.pilots[0].mech.position;
            let original_gravity = runtime.pilots[0].mech.gravity;
            let original_climb = runtime.pilots[0].mech.climb_divisor;
            let original_count = runtime.actors.len();
            assert_eq!(runtime.pilots[0].mech.power, PowerState::at_spawn());
            apply_launch(
                &mut runtime,
                &mut report,
                archive.bytes(),
                &launch,
                settings.durability_scale,
            );
            assert_eq!(
                runtime.pilots[0].mech.power,
                PowerState::at_spawn(),
                "{scene}: career replacement must retain startup"
            );
            assert_eq!(
                runtime.pilots[0].mech.spawn_landing_grace, grace,
                "{scene}: player arrival policy"
            );
            assert_eq!(runtime.pilots[0].mech.position, original_position);
            assert_eq!(runtime.pilots[0].mech.gravity, original_gravity);
            assert_eq!(runtime.pilots[0].mech.climb_divisor, original_climb);
            let crew: Vec<_> = runtime
                .ai
                .iter()
                .enumerate()
                .filter(|(_, a)| a.actor_index >= original_count)
                .map(|(i, _)| i)
                .collect();
            assert_eq!(crew.len(), 2);
            for (seat, &index) in crew.iter().enumerate() {
                let actor = &runtime.ai[index];
                assert_eq!(actor.formation_slot, seat as i32 + 1);
                assert!(!actor.engage_at_will, "{scene}: a lance mate holds fire");
                assert_eq!(
                    actor.config,
                    mercs_sim::ai::AiConfiguration::from_serialized_state(deployed[seat]),
                    "{scene}: lance {} takes the authored-spawn conversion",
                    seat + 1
                );
                assert_eq!(
                    runtime.lance_voices.voice_of(seat as i32 + 1),
                    Some(i32::from(deployed[seat][7])),
                    "{scene}: lance {} voice",
                    seat + 1
                );
            }
            assert_ne!(runtime.ai[crew[0]].config, runtime.ai[crew[1]].config);
            // The zero range survives the deploy chain and is substituted here.
            assert_eq!(runtime.ai[crew[1]].config.far_range, 25_000);
            for &index in &crew {
                let mech = &runtime.ai[index].mech;
                assert_eq!(mech.power, PowerState::at_spawn());
                assert_eq!(
                    mech.spawn_landing_grace, grace,
                    "{scene}: crew arrival policy"
                );
                assert_eq!(mech.gravity, original_gravity);
                assert_eq!(mech.climb_divisor, original_climb);
            }
            if scene != "ran1scn1" || !grace {
                continue;
            }
            let world = mercs_app::world::assemble(archive.bytes(), &closure);
            world.install(&mut runtime, &report.statics);
            assert_eq!(
                runtime.pilots[0].mech.position.y, 10000.,
                "reproduce the reported altitude"
            );
            let legs = |mech: &mercs_sim::mech::MechState| [mech.sections[6], mech.sections[7]];
            let player_legs = legs(&runtime.pilots[0].mech);
            let crew_legs: Vec<_> = crew.iter().map(|i| legs(&runtime.ai[*i].mech)).collect();
            runtime.step(&MechInput::default());
            assert_eq!(runtime.pilots[0].mech.power.state, power::STARTING);
            assert!(
                runtime
                    .sounds
                    .iter()
                    .any(|sound| sound.resource == mercs_sim::audio::STARTUP_SOUND),
                "the normal reactor startup cue must be requested"
            );
            assert!((1086..=1448).contains(&runtime.pilots[0].mech.power.timer_tick));
            for _ in 0..2200 {
                runtime.step(&MechInput::default());
            }
            assert_eq!(runtime.pilots[0].mech.power.state, power::RUNNING);
            assert!(
                runtime.pilots[0].mech.supported && !runtime.pilots[0].mech.spawn_landing_grace
            );
            assert_eq!(
                legs(&runtime.pilots[0].mech),
                player_legs,
                "initial drop must not damage either leg"
            );
            for (&index, before) in crew.iter().zip(crew_legs) {
                let mech = &runtime.ai[index].mech;
                assert!(mech.supported && !mech.spawn_landing_grace);
                assert_eq!(legs(mech), before, "crew arrival must be harmless too");
            }
            // The policy is single use: a later hard fall still damages both legs.
            runtime.pilots[0].mech.position.y = 1.;
            runtime.pilots[0].mech.supported = false;
            runtime.pilots[0].mech.motion_y.velocity = -35.;
            runtime.pilots[0].mech.step(&MechInput::default(), 1);
            assert!(
                runtime.pilots[0]
                    .mech
                    .last_landing_damage
                    .is_some_and(|damage| damage > 0.)
            );
        }
    }
}

/// **The career's lance joins the player's group's own formation.** Each mate
/// is appended after the group's members and stands where the group's rebased
/// template puts that slot, from the group's placement, which is where the
/// player stands as its anchor. Checked through `apply_launch` for none to
/// three mates on a generated scene, rotated anchors, the one scene that
/// authors a player-group ally, a template too short for a fourth Mech and a
/// formation the closure does not resolve.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn campaign_lance_joins_the_player_groups_formation() {
    use mercs_sim::formation::{classic_anchor_placement, classic_member_placement};
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let root = std::env::temp_dir().join(format!("mercs-lance-formation-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.unit_name = "Formation regression".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&archive);
    shell.finish_cinematic();
    stand_up_a_lance(&mut shell);
    shell.select_offer(0);
    review_briefing(&mut shell, &archive);
    let Effect::Launch(full) = shell.launch() else {
        panic!("career must launch");
    };
    let mut full = full;
    let mut third = full.lance[1].clone();
    third.person_name = "Wing 3".into();
    full.lance.push(third);
    assert_eq!(full.lance.len(), 3);

    let generated =
        mercs_campaign::random_contract::generate("RAN1CAM1", 3044, 32202, &archive).unwrap();
    let mut resources = assembly::bwd_resources(archive.bytes());
    resources.extend(generated.resources);
    let mut rotated = 0;
    for scene in [
        "ran1scn1", "bet1scn1", "big1scn1", "med1scn1", "sig2scn1", "mcc2scn1", "wou1scn1",
    ] {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        for mates in 0..=3 {
            let mut launch = full.clone();
            launch.lance.truncate(mates);
            let mut settings = crate::stand_ins(&flight_rules(None));
            settings.place_player_at_spawn = true;
            let (mut runtime, mut report) =
                assembly::assemble(archive.bytes(), &closure, &groups, &catalog, settings).unwrap();

            // Independently of the report: the player's group, its anchor, and
            // what the authored members were given before the launch.
            let group = &groups.groups[usize::from(report.player_group)];
            let player_index = runtime.pilots[0].actor_index.unwrap();
            let anchor = runtime.actors[player_index];
            let authored: Vec<(usize, i32, mercs_sim::formation::MemberPlacement)> = runtime
                .ai
                .iter()
                .filter(|a| a.group == report.player_group)
                .map(|a| {
                    (
                        a.actor_index,
                        a.formation_slot,
                        runtime.actors[a.actor_index],
                    )
                })
                .collect();
            let original_count = runtime.actors.len();
            if anchor.heading_degrees.rem_euclid(360.) != 0. {
                rotated += 1;
            }
            assert_eq!(
                (
                    runtime.pilots[0].mech.position.x,
                    runtime.pilots[0].mech.position.z
                ),
                (anchor.x, anchor.z),
                "{scene}: the player stands at the group's placement"
            );

            apply_launch(
                &mut runtime,
                &mut report,
                archive.bytes(),
                &launch,
                settings.durability_scale,
            );

            let crew: Vec<usize> = (0..runtime.ai.len())
                .filter(|i| runtime.ai[*i].actor_index >= original_count)
                .collect();
            assert_eq!(crew.len(), mates, "{scene}: every mate flies");
            for (k, &index) in crew.iter().enumerate() {
                let actor = &runtime.ai[index];
                let slot = group.appended_members + k;
                let expected = match group.formation {
                    Some(formation) => classic_member_placement(
                        mercs_sim::formation::GroupPlacement {
                            x: anchor.x,
                            y: anchor.y,
                            z: anchor.z,
                            heading_degrees: anchor.heading_degrees,
                        },
                        // In the scene's frame with the marker (R14).
                        mercs_assets::instantiate::slot_in_scene_frame(formation.slots[slot]),
                    ),
                    None => classic_anchor_placement(mercs_sim::formation::GroupPlacement {
                        x: anchor.x,
                        y: anchor.y,
                        z: anchor.z,
                        heading_degrees: anchor.heading_degrees,
                    }),
                };
                let what = format!("{scene} with {mates}: mate {k}");
                assert_eq!(actor.formation_slot, slot as i32, "{what} slot");
                let at = actor.mech.position;
                assert_eq!(
                    (at.x, at.y, at.z),
                    (expected.x, expected.y, expected.z),
                    "{what}"
                );
                assert_eq!(
                    actor.mech.heading_degrees, expected.heading_degrees,
                    "{what}"
                );
                assert_eq!(
                    runtime.actors[actor.actor_index], expected,
                    "{what} placement"
                );
                let handle = runtime.actor_handles[actor.actor_index].unwrap();
                let object = runtime.world.actors.get(i32::from(handle.slot())).unwrap();
                assert_eq!(object.position, at, "{what} world object");
                // Only points 2 and 3, slots 1 and 2, can be spoken to.
                if slot <= 2 {
                    assert_eq!(
                        runtime.lance_voices.voice_of(slot as i32),
                        Some(i32::from(launch.lance[k].attributes[7])),
                        "{what} voice"
                    );
                }
                println!(
                    "{what}: slot {slot} at ({:.0}, {:.0}) from the player, facing {:.0}",
                    at.x - anchor.x,
                    at.z - anchor.z,
                    actor.mech.heading_degrees
                );
            }
            // The mission's own members of the player's group are untouched.
            for (actor_index, slot, placement) in &authored {
                let actor = runtime
                    .ai
                    .iter()
                    .find(|a| a.actor_index == *actor_index)
                    .unwrap();
                assert_eq!(actor.formation_slot, *slot, "{scene}: authored ally slot");
                assert_eq!(
                    runtime.actors[*actor_index], *placement,
                    "{scene}: authored ally"
                );
            }
            if scene == "sig2scn1" {
                assert_eq!(authored.len(), 1, "sig2scn1 authors one ally");
                assert_eq!(group.appended_members, 2);
            }
            if scene == "wou1scn1" {
                assert!(
                    group.formation.is_none(),
                    "wou1scn1's template is not loaded"
                );
            }
        }
    }
    assert!(rotated >= 3 * 4, "rotated anchors are exercised");
}

/// **The owner's Defend flight of 2026-09-23 as a launch**: the
/// `checklist-defend` company with its third pilot seated, three wingmen, on
/// the board's random offer at the seed the owner's save carried (`Ran4Cam1`,
/// 3334). The archive comes back with it, and the archive's path, which the
/// mission build reads its sky from.
fn owners_defend_launch(
    tag: &str,
) -> (Archive, std::path::PathBuf, mercs_campaign::career::Launch) {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let root = std::env::temp_dir().join(format!("mercs-defend-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = SaveStore::new(root.clone());
    let mut shell = crate::checklist_saves::commander_lance(&archive, &store).unwrap();

    // The third pilot in the free Mech, as the owner flew: three wingmen.
    let career = shell.career.as_ref().unwrap();
    let pilot = career
        .crew
        .iter()
        .find(|p| !p.is_player && p.assigned_mech.is_none())
        .and_then(|p| p.identity)
        .unwrap();
    let mech = career
        .hangar
        .iter()
        .find(|m| m.assigned_crew.is_none())
        .and_then(|m| m.identity)
        .unwrap();
    shell.assign(pilot, mech);

    // The owner's contract: the board's random offer at the seed the owner's
    // save carried.
    let contract = shell.contract.as_mut().unwrap();
    let year = contract.campaign_year;
    let random = contract.offers.iter().position(|o| o.random).unwrap();
    let generated = mercs_campaign::random_contract::generate(
        &contract.offers[random].definition,
        year,
        3334,
        &archive,
    )
    .unwrap();
    assert!(
        generated.briefing.starts_with("Defend"),
        "{}",
        generated.briefing
    );
    contract.offers[random].generated = Some(generated);
    shell.select_offer(random);
    shell.select_tab(mercs_shell::Tab::Contracts);
    shell.accept_offer(&archive);
    assert!(
        matches!(shell.depart(&archive), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
    let Effect::Launch(launch) = shell.launch() else {
        panic!("{:?}", shell.notice)
    };
    assert_eq!(launch.lance.len(), 3);
    let _ = std::fs::remove_dir_all(&root);
    (archive, path, *launch)
}

/// **The player set down half way to the Javelin** before the first tick,
/// standing still there, the lance walking up to him.
///
/// On the owner's Defend contract the Javelin waits powered down at
/// (-520, 520) m, 735 m from the player's start. Since `RULE` 64 (R14) the
/// lance is seated where both builds seat it, facing the player's way (180,
/// away from the Javelin): the Crab, the Centurion and the Clint at
/// (-85, 85), (85, 85) and (170, 170) m. None finds the Javelin in 30,000
/// ticks, so nothing fights: the Crab, on its side, powers up 615 m from it
/// facing away and walks in to 646 m. The seats before (mirrored in x,
/// facing 0) stood the Centurion on the same spot facing the Javelin, and it
/// found it by tick 2,000. Set down a quarter of the way (184 m) the lance
/// stops 630 m and more from it and still finds nothing; half way (367 m)
/// it finds the Javelin walking up, as the owner's flight brought his lance
/// to it. The player still fires nothing.
fn the_player_half_way_to_the_javelin(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    chassis: &[String],
) {
    let javelin = runtime
        .ai
        .iter()
        .find(|ai| chassis.get(ai.actor_index).map(String::as_str) == Some("javelin"))
        .expect("the Defend contract fields a Javelin")
        .mech
        .position;
    let player = runtime.pilots[0]
        .actor_index
        .and_then(|index| runtime.actor_handles.get(index).copied().flatten())
        .expect("the player's world handle");
    let from = runtime.pilots[0].mech.position;
    assert!(runtime.place_actor(
        player,
        mercs_sim::movement::Vector3 {
            x: from.x + (javelin.x - from.x) / 2.0,
            y: from.y,
            z: from.z + (javelin.z - from.z) / 2.0,
        },
    ));
}

/// **A lance on *Engage at Will* fights the enemy and leaves the player
/// alone**: the owner's flight of 2026-09-23 on `checklist-defend`'s Defend
/// contract, `Ran4Cam1` at seed 3334, with three wingmen and the player
/// standing still.
///
/// That flight found two faults with one cause and a third behind them. A
/// follower's sighting was forwarded to its leader aimed at handle 0, because
/// nothing wrote the active handle the forward gate sends; the leader sent a
/// wingman after nothing, its *target lost* rule succeeded at once, and it
/// announced a kill on every tick while never firing. With that fixed, the
/// first real kill exposed the third: the pass walked on down `attack`'s list
/// after resuming `follow`, and its last rule sent the wingmen after the
/// restored formation anchor, the player, who took critical hits from them.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_lance_on_engage_at_will_fights_the_enemy_and_leaves_the_player_alone() {
    use mercs_sim::ai::{ActorAllegiance, TargetFamily, TargetHandle};
    use mercs_sim::lance_voices::{Line, VOICES};
    let (archive, path, launch) = owners_defend_launch("lance");

    let sound = crate::audio::SoundHost::null(archive.bytes());
    let Some(MissionBuild { mut client, .. }) = build_mission(
        archive.bytes(),
        path.to_str().unwrap(),
        &[],
        None,
        Some(&launch),
        sound,
    ) else {
        panic!("the mission should build")
    };
    let runtime = &mut client.sim.runtime;
    runtime.speech = true;
    let player = runtime.pilots[0]
        .actor_index
        .and_then(|index| runtime.actor_handles.get(index).copied().flatten())
        .expect("the player's world handle");
    the_player_half_way_to_the_javelin(runtime, &client.actor_chassis);
    let kill_lines: Vec<i32> = VOICES
        .iter()
        .map(|v| v[Line::Kill as usize].sound)
        .collect();
    let hostile = |runtime: &mercs_sim::mission_runtime::MissionRuntime, handle: u16| {
        let handle = TargetHandle(handle);
        handle.family() == Some(TargetFamily::Actor)
            && runtime
                .world
                .actors
                .get(i32::from(handle.slot()))
                .and_then(|a| a.allegiance)
                == Some(ActorAllegiance::Opposing)
    };

    let mut engaged_at = None;
    let mut first_death = None;
    let mut kills_before_a_death = 0;
    let mut kill_lines_spoken = 0;
    for tick in 0..30_000 {
        if tick == 1_700 {
            assert_eq!(
                runtime.issue_order(0, mercs_sim::command_computer::ALL_POINTS, 1),
                3,
                "every wingman takes Engage at Will"
            );
        }
        runtime.step(&mercs_sim::mech::MechInput::default());
        for line in runtime.spoken.drain(..) {
            if kill_lines.contains(&line.head) {
                kill_lines_spoken += 1;
                if first_death.is_none() {
                    kills_before_a_death += 1;
                }
            }
        }
        if first_death.is_none()
            && runtime.ai.iter().any(|ai| {
                ai.group != runtime.pilots[0].group
                    && runtime
                        .actor_handles
                        .get(ai.actor_index)
                        .copied()
                        .flatten()
                        .and_then(|h| runtime.world.flags(h))
                        .is_some_and(mercs_sim::objectives::is_destroyed)
            })
        {
            first_death = Some(tick);
        }
        for ai in runtime
            .ai
            .iter()
            .filter(|ai| ai.group == runtime.pilots[0].group)
        {
            let hunting = ai.rules.state == mercs_sim::ai::AiState::Target as i16
                || ai.rules.state == mercs_sim::ai::AiState::Attack as i16;
            assert!(
                !(hunting && ai.rules.targets.working == player.0),
                "t{tick}: a wingman in state {} is after the player",
                ai.rules.state
            );
            if engaged_at.is_none()
                && ai.rules.state == mercs_sim::ai::AiState::Attack as i16
                && hostile(runtime, ai.rules.targets.working)
            {
                engaged_at = Some(tick);
            }
        }
    }
    println!(
        "engaged at {engaged_at:?}, first enemy down at {first_death:?}, \
         {kill_lines_spoken} kill lines"
    );
    assert!(
        engaged_at.is_some(),
        "a wingman reaches attack against a hostile"
    );
    assert_eq!(
        kills_before_a_death, 0,
        "no kill is announced before one happens"
    );
    assert!(first_death.is_some(), "the lance brings the enemy down");
    // **The lance's kill pays** (owner flight, 2026-09-23: three Mechs down,
    // "confirmed kills 1"). The handoff's `+0x1E` counts every enemy Mech
    // destroyed, whoever killed it; the player's own tally, which the pilot's
    // record and salvage read, stays at the player's.
    assert_eq!(runtime.confirmed_kills(), 0, "the player fired nothing");
    assert_eq!(
        runtime.handoff_kills(),
        (1, 0),
        "the Javelin the lance killed is in the handoff"
    );
    assert!(
        (1..=2).contains(&kill_lines_spoken),
        "one line per addressable wingman at most, not one per tick"
    );
}

/// **The lance takes the profile its group's record gives a follower**, as
/// the original's record change installs it for the player's group too
/// (`0x1000BA52`). A reach or discovery record gives FRECON, which declares the
/// recon state `DEFLT` does not and closes to attack at 250 m rather than
/// 350 m; every record sets `0x40` among the order flags. Before this the lance
/// kept `DEFLT` alone for the whole mission.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_campaign_lance_takes_its_groups_record_profile() {
    // a_campaign_lance_shows_on_the_radar_as_friendlies
    // **The lance is on the radar, as friendlies.** The shell's spawn-chunk
    // builder writes the contact flag word `GPS +0x22 = 0x0400` for every lance
    // slot (`0x10052540`; *The record around the block* in
    // `campaign-personnel.md`), and the radar draws only an actor carrying
    // `0x1400`. The launch pushed its wingmen with no flags, so none was ever
    // drawn (owner flight, 2026-09-23).
    {
        let (archive, path, launch) = owners_defend_launch("radar");
        let sound = crate::audio::SoundHost::null(archive.bytes());
        let Some(MissionBuild { mut client, .. }) = build_mission(
            archive.bytes(),
            path.to_str().unwrap(),
            &[],
            None,
            Some(&launch),
            sound,
        ) else {
            panic!("the mission should build")
        };
        // Past the power-up, so nobody is still dormant.
        for _ in 0..1_800 {
            client.runtime.step(&mercs_sim::mech::MechInput::default());
        }
        let state = mercs_app::hud::state_from_runtime(
            &client.runtime,
            None,
            &mercs_app::hud::HudSources {
                scene: "",
                actor_names: &[],
                actor_pilots: &[],
                player_chassis: "",
                statics: &[],
                objectives_shown: false,
                objective_tables: &[],
                radar_mode: 1,
                radar_range: 200_000.0,
                pane_modes: [0; mercs_render::hud::PANE_COUNT],
                tracking: None,
                group_teams: &[],
            },
        );
        let friendly = state
            .contacts
            .iter()
            .flatten()
            .filter(|c| c.relation == mercs_render::hud::Relation::Friendly)
            .count();
        assert_eq!(
            friendly,
            launch.lance.len(),
            "a_campaign_lance_shows_on_the_radar_as_friendlies: every wingman is a green blip"
        );
    }
    let (archive, path, launch) = owners_defend_launch("profile");
    let sound = crate::audio::SoundHost::null(archive.bytes());
    let Some(MissionBuild { mut client, .. }) = build_mission(
        archive.bytes(),
        path.to_str().unwrap(),
        &[],
        None,
        Some(&launch),
        sound,
    ) else {
        panic!("the mission should build")
    };
    let runtime = &mut client.runtime;
    for _ in 0..20 {
        runtime.step(&mercs_sim::mech::MechInput::default());
    }
    let star = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|star| star.group_index == i32::from(runtime.pilots[0].group))
        .expect("the player's group has a star");
    let record = runtime.mission.current_objective[star].expect("a live record");
    let kind = runtime.mission.spec.stars[star].objectives[record].kind_mask;
    let recon = matches!(kind.trailing_zeros(), 3 | 5 | 8);
    println!("the player's group is on record {record}, kind {kind:#x}");
    let lance: Vec<_> = runtime
        .ai
        .iter()
        .filter(|ai| ai.group == runtime.pilots[0].group)
        .collect();
    assert_eq!(lance.len(), 3, "three wingmen");
    for ai in lance {
        assert_ne!(ai.order_flags & 0x40, 0, "the record's flag");
        assert_eq!(
            ai.layers.declares(mercs_sim::ai::AiState::Recon as i16),
            recon,
            "FRECON installed exactly when the record is a reach or discovery"
        );
    }
    // Here the player's group is on a destroy record, kind `0x2`, so the
    // follower's profile is the destroy one and declares no recon.
}

/// The career's Mechs reach a scene only through `userstar`, and the scenes
/// that include none are exactly the four that author their own player
/// roster. The owner chose the original's behaviour for them on 2026-09-23:
/// the scene's own Mech and allies fly, and no career Mech takes part.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn only_the_four_scenes_with_their_own_roster_keep_the_career_out() {
    let archive = archive();
    let resources = assembly::bwd_resources(archive.bytes());
    let scenes = assembly::mission_scenes(&resources);
    let mut kept_out: Vec<String> = scenes
        .iter()
        .filter(|scene| !career_lance_reaches(&assembly::closure_of(&resources, scene)))
        .map(|scene| scene.to_ascii_lowercase())
        .collect();
    kept_out.sort();
    println!(
        "{} mission scenes, {} without userstar: {kept_out:?}",
        scenes.len(),
        kept_out.len()
    );
    assert!(scenes.len() >= 100, "a census, not an empty archive");
    assert_eq!(kept_out, ["mcc4scn1", "out3scn1", "sig2scn1", "sig4scn1"]);
    // Each still assembles, with the scene's own player unit in the seat.
    for (scene, chassis) in [
        ("mcc4scn1", "stalker"),
        ("out3scn1", "kodiak"),
        ("sig2scn1", "pegasus"),
        ("sig4scn1", "victor"),
    ] {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let (runtime, report) = assembly::assemble(
            archive.bytes(),
            &closure,
            &groups,
            &catalog,
            crate::stand_ins(&flight_rules(None)),
        )
        .unwrap();
        let allies = runtime
            .ai
            .iter()
            .filter(|a| a.group == runtime.pilots[0].group)
            .count();
        println!(
            "{scene}: player {} / {}, class {}, {} t, {} allies in the player group",
            report.player_chassis,
            report.player_configuration,
            runtime.pilots[0].mech.spec.actor_class,
            runtime.pilots[0].mech.spec.tonnage,
            allies
        );
        assert!(
            report.player_chassis.eq_ignore_ascii_case(chassis),
            "{scene}: the scene's own player unit"
        );
    }

    // A generated contract's scene is a copy of a template that includes
    // `userstar`, so the career always flies it.
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let mut generated_scenes = 0;
    for digit in 1..=9 {
        let definition = format!("RAN{digit}CAM1");
        let Ok(generated) =
            mercs_campaign::random_contract::generate(&definition, 3044, 6678, &archive)
        else {
            continue;
        };
        let mut resources = resources.clone();
        resources.extend(generated.resources);
        let scene = format!("ran{digit}scn1");
        assert!(
            career_lance_reaches(&assembly::closure_of(&resources, &scene)),
            "{definition}: the career flies a generated contract"
        );
        generated_scenes += 1;
    }
    println!("{generated_scenes} generated contract scenes include userstar");
    assert!(generated_scenes > 0);
}

/// **A contract restarted as the other preset settles as the same result
/// from a fresh launch** (X1, the owner's Q28 of stage 4): the attempt
/// flown under the launch's Enhanced and abandoned for a restart as Classic
/// settles nothing, the restarted flight is Classic's (durability one) with
/// the same launch, its return carries the launch's ruleset, and its result
/// settles the career exactly as the same contract flown from a fresh
/// launch, which nothing restarted, settles it.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_restarted_contract_settles_as_the_same_result_from_a_fresh_launch() {
    use crate::preset_restart::{Relaunch, Side};
    use mercs_app::runner::Simulation;
    let archive = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let briefed = |name: &str| {
        let root =
            std::env::temp_dir().join(format!("mercs-restart-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut shell = Shell::new(SaveStore::new(root));
        shell.new_career();
        shell.form.unit_name = "Restart test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_offer(0);
        review_briefing(&mut shell, &archive);
        let Effect::Launch(launch) = shell.launch() else {
            panic!("a launch: {:?}", shell.notice);
        };
        (shell, *launch)
    };
    let flown = |app: &mut App| {
        let idle = mercs_app::input::ActionState::default();
        for _ in 0..(3 * 181) {
            app.client.step(&idle);
        }
    };
    let built = |launch: &mercs_campaign::career::Launch| {
        let sound = crate::audio::SoundHost::null(archive.bytes());
        let built = build_mission(archive.bytes(), &path, &[], None, Some(launch), sound)
            .expect("the contract's scene assembles");
        let flight = Flight {
            launch: launch.clone(),
            career_flies: career_lance_reaches(&built.closure),
            abandoned: false,
            flies_again: true,
            over_since: None,
        };
        (App::new(built.client, None, Some(flight)), built.closure)
    };

    // A fresh launch, flown and settled.
    let (mut fresh_shell, fresh_launch) = briefed("fresh");
    let (mut fresh, fresh_closure) = built(&fresh_launch);
    assert_eq!(fresh.restart.side(), Side::Enhanced);
    flown(&mut fresh);
    let fresh_return = mission_return(&fresh, fresh.campaign.as_ref().unwrap(), &fresh_closure);
    drop(fresh);

    // The same contract: an attempt abandoned for a restart as Classic.
    let (mut shell, launch) = briefed("restarted");
    assert_eq!(
        launch, fresh_launch,
        "the same contract, lance and loadouts"
    );
    let at_launch = shell.career.clone();
    let (mut attempt, _) = built(&launch);
    flown(&mut attempt);
    let relaunch = Relaunch {
        bytes: archive.bytes(),
        path: &path,
        arguments: &[],
        requested_mech: None,
        launch: Some(&launch),
    };
    let Ok(restarted) = crate::preset_restart::restart(attempt, &relaunch, Side::Classic) else {
        panic!("the restart assembles");
    };
    crate::preset_restart::set_levers_resolved(false);
    assert_eq!(
        shell.career, at_launch,
        "the abandoned attempt settles nothing"
    );
    assert!(shell.contract.as_ref().unwrap().mission_pending);
    let mut app = restarted.app;
    assert_eq!(app.restart.side(), Side::Classic);
    assert_eq!(app.restart.restarts(), 1);
    assert_eq!(
        app.client.runtime.pilots[0].mech.spec.durability_scale, 1.0,
        "Classic's"
    );
    let flight = app.campaign.as_ref().unwrap();
    assert_eq!(flight.launch, launch);
    assert!(!flight.abandoned && flight.over_since.is_none());
    assert!(flight.flies_again, "the menu says what leaving it does");
    flown(&mut app);
    let returned = mission_return(&app, app.campaign.as_ref().unwrap(), &restarted.closure);
    assert_eq!(returned.launched_under, fresh_return.launched_under);
    assert_eq!(returned.launched_under, resolved_ruleset(Some(&launch)));
    assert_eq!(returned.result, fresh_return.result);
    assert_eq!(returned.handoff, fresh_return.handoff);
    drop(app);

    // The restarted flight's result settles both careers alike.
    shell.mission_returned(returned.clone());
    fresh_shell.mission_returned(returned);
    let (settled, fresh_settled) = (shell.career.unwrap(), fresh_shell.career.unwrap());
    assert_eq!(settled.balance, fresh_settled.balance);
    assert_eq!(settled.records, fresh_settled.records);
    assert_eq!(settled.hangar, fresh_settled.hangar);
    assert_eq!(settled.records.missions_flown, 1, "settled once");
}

/// One campaign scene built as the client builds a flight, under `preset`
/// pinned as a replay pins its recording's (G14's census).
fn census_build(
    bytes: &[u8],
    scene: &str,
    preset: mercs_campaign::ruleset::Ruleset,
) -> Option<MissionBuild> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let arguments = vec![scene.to_owned(), "--mech".to_owned(), "catapult".to_owned()];
    let sound = crate::audio::SoundHost::null(bytes);
    crate::campaign::pin_ruleset(Some(preset));
    let built = build_mission(
        bytes,
        &path,
        &arguments,
        Some("catapult".to_owned()),
        None,
        sound,
    );
    crate::campaign::pin_ruleset(None);
    let mut built = built?;
    built.client.flight_recording = None;
    built.client.flight_playback = None;
    (built.scene.eq_ignore_ascii_case(scene)).then_some(built)
}

/// **G14's census: every objective record of every campaign scene that
/// decides on its first evaluation**, in both presets, each built as the
/// client builds a flight and flown idle `MERCS_TICKS` (20,000) with the
/// player's Mech kept whole: what decided it (`mercs_app::objective_census`)
/// and, beside it, every record still pending whose first evaluation would
/// decide at once if it were released (`prospective`). One tab-separated
/// row a record (`census\t...`); `MERCS_CENSUS_SCENES` narrows the scenes.
/// A diagnostic: it asserts only that the scenes build.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn every_record_that_decides_on_its_first_evaluation() {
    use mercs_app::objective_census;
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let bytes = archive.bytes();
    let ticks: i32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let only: Option<Vec<String>> = std::env::var("MERCS_CENSUS_SCENES").ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .collect()
    });
    let scenes: Vec<String> = assembly::mission_scenes(&assembly::bwd_resources(bytes))
        .into_iter()
        .filter(|s| !s.to_ascii_lowercase().starts_with("mis"))
        .filter(|s| {
            only.as_ref()
                .is_none_or(|o| o.contains(&s.to_ascii_lowercase()))
        })
        .collect();
    println!("{}", objective_census::HEADER);
    let mut built_count = 0;
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        for scene in &scenes {
            let Some(mut built) = census_build(bytes, scene, preset) else {
                println!("census-skip\t{name}\t{scene}\tdoes not build");
                continue;
            };
            built_count += 1;
            let tables = built.client.objective_tables.clone();
            let runtime = &mut built.client.runtime;
            let idle = objective_census::fly_idle(runtime, ticks);
            for line in objective_census::rows(name, scene, runtime, &tables, &idle) {
                println!("{line}");
            }
            for line in objective_census::table_rows(name, scene, runtime, &tables, &idle) {
                println!("{line}");
            }
        }
    }
    println!(
        "census: {} scenes, {built_count} flights of {ticks} ticks",
        scenes.len()
    );
    assert!(built_count > 0);
}

/// **G14's census over random contracts as generated**: the same idle
/// census over 25 contracts (5 years x 5 seeds, as G13's binding census),
/// each assembled as the client assembles a contract, under each preset's
/// rules.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn every_random_contract_record_that_decides_on_its_first_evaluation() {
    use mercs_app::objective_census;
    use mercs_campaign::ruleset::Ruleset;
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = archive()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let ticks: i32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let base = assembly::bwd_resources(archive.bytes());
    println!("{}", objective_census::HEADER);
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        crate::campaign::pin_ruleset(Some(preset));
        let rules = flight_rules(None);
        crate::campaign::pin_ruleset(None);
        for year in [3044, 3046, 3048, 3050, 3054] {
            for seed in [1, 10000, 32202, 65000, 7654321] {
                let generated =
                    mercs_campaign::random_contract::generate("RAN1CAM1", year, seed, &archive)
                        .unwrap();
                let mut resources = base.clone();
                resources.extend(generated.resources.clone());
                let closure = assembly::closure_of(&resources, "ran1scn1");
                let groups = mercs_assets::groups::assemble(&closure, |_| None);
                let (mut runtime, report) = assembly::assemble(
                    archive.bytes(),
                    &closure,
                    &groups,
                    &catalog,
                    crate::stand_ins(&rules),
                )
                .expect("random mission assembles");
                let world = mercs_app::world::assemble(archive.bytes(), &closure);
                world.install(&mut runtime, &report.statics);
                runtime.unbound_targets = rules.unbound_targets;
                mercs_sim::unbound_targets::rebind(&mut runtime, "ran1scn1", &report.registrations);
                let tables = assembly::mission_tables(&closure);
                let idle = objective_census::fly_idle(&mut runtime, ticks);
                let label = format!("{name} {year}/{seed}");
                for line in objective_census::rows(&label, "ran1scn1", &runtime, &tables, &idle) {
                    println!("{line}");
                }
                for line in
                    objective_census::table_rows(&label, "ran1scn1", &runtime, &tables, &idle)
                {
                    println!("{line}");
                }
            }
        }
    }
}

/// **R16: lut4's ravine group and wol1's rescue helicopter, in both
/// presets**, each scene built as the client builds a flight (its levers
/// unset) and flown by `mercs_app::held_watch`'s scripts with the player
/// kept whole: on lut4 he walks at 25 m/s straight at the ravine's Timber
/// Wolf and stops 50 m from it (16,000 ticks); on wol1 he stands at his
/// start, or defends the three hills in turn (each defender destroyed ten
/// seconds after it comes within 300 m of him), 60,000 ticks. Each preset
/// once at its own column and once at both builds' rules (held as
/// authored, the helicopter left to the table), as a recording made before
/// version 67 replays.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn lut4s_ravine_group_and_wol1s_helicopter_in_both_presets() {
    use mercs_app::held_watch::{self, Pilot};
    use mercs_campaign::ruleset::{CraftDefence, HeldWake, Ruleset};
    let archive = archive();
    let bytes = archive.bytes();
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        let authored = Ruleset {
            rules: mercs_campaign::ruleset::Rules {
                held_wake: HeldWake::Authored,
                craft_defence: CraftDefence::Authored,
                ..preset.rules
            },
            ..preset
        };
        for (column, rules) in [("column", preset), ("both builds'", authored)] {
            let mut built = census_build(bytes, "lut4scn1", rules).expect("lut4 builds");
            let label = format!("lut4 {name} {column}");
            let walk = Pilot::Walks {
                to: mercs_sim::movement::Vector3 {
                    x: -2_000.0,
                    y: 0.0,
                    z: -18_600.0,
                },
                pace: 14.0,
                from: 0,
                short: 5_000.0,
            };
            let seen = held_watch::watch(
                &mut built.client.runtime,
                &label,
                &[1],
                None,
                &walk,
                16_000,
                1_810,
            );
            assert_eq!(seen.actors.len(), 3, "{label}");
            if rules == preset {
                // One sights him inside its 400 m and the leader sends the
                // group, one actor a tick; each is running before he is
                // within 150 m of it.
                assert!(
                    seen.actors
                        .iter()
                        .any(|a| a.woke.is_some_and(|(_, d)| d <= 40_100.0)),
                    "{label}: one wakes with him inside its 400 m: {:?}",
                    seen.actors
                );
                for actor in &seen.actors {
                    actor.woke.expect("awake on sight");
                    let (_, distance) = actor.running.expect("its reactor runs");
                    assert!(
                        distance > 15_000.0,
                        "{label}: running before he reaches it: {actor:?}"
                    );
                }
            } else {
                for actor in &seen.actors {
                    assert_eq!(
                        actor.woke, None,
                        "{label}: asleep, as both builds: {actor:?}"
                    );
                }
            }

            for defends in [false, true] {
                let mut built = census_build(bytes, "wol1scn1", rules).expect("wol1 builds");
                let runtime = &mut built.client.runtime;
                let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
                assert!(craft.is_some(), "the helicopter is watched");
                let pilot = if defends {
                    Pilot::Defends {
                        hills: held_watch::hills_of(runtime, &[1, 2, 3]),
                        pace: 14.0,
                        from: 0,
                        short: 15_000.0,
                        reach: 30_000.0,
                        after: 1_810,
                    }
                } else {
                    Pilot::Stands
                };
                let label = format!(
                    "wol1 {name} {column} {}",
                    if defends { "defended" } else { "standing" }
                );
                let seen =
                    held_watch::watch(runtime, &label, &[1, 2, 3], craft, &pilot, 60_000, 3_620);
                let destroyed = seen.craft.as_ref().and_then(|c| c.destroyed);
                let star = runtime.mission.player_star().expect("the player's star");
                let dropships = [
                    runtime.mission.objectives[star][13].status,
                    runtime.mission.objectives[star][14].status,
                ];
                println!(
                    "{label}: the helicopter destroyed at {destroyed:?}, the DropShip records {dropships:?}"
                );
                if rules == preset && !defends {
                    assert!(destroyed.is_some(), "{label}: undefended, it dies");
                } else {
                    assert_eq!(destroyed, None, "{label}: it lives");
                    assert_eq!(
                        dropships,
                        [mercs_sim::mission::Status::Succeeded; 2],
                        "{label}: its charges"
                    );
                }
            }
        }
    }
}

/// **R16r: the holds that wake on sight and wol1's helicopter as the
/// lowest priority, in both presets**, each scene built as the client
/// builds a flight (its levers unset) at each preset's column. lut2, lut4
/// and lut5: every hold `held_wake::HOLDS` names is held as `0x400` in the
/// built runtime (its table record and the kind the order paths read).
/// wol1, by `mercs_app::held_watch`'s scripts with the
/// player kept whole: a lancemate engaging Alpha's pair while the
/// helicopter passes (neither turns to it), and the player arriving while a
/// defender is on it (it turns on him as he comes inside its range).
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_named_holds_and_wol1s_lowest_priority_helicopter_in_both_presets() {
    use mercs_app::held_watch::{self, Pilot};
    use mercs_campaign::ruleset::Ruleset;
    use mercs_sim::mission::kind;
    let archive = archive();
    let bytes = archive.bytes();
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        for scene in ["lut2scn1", "lut4scn1", "lut5scn1"] {
            let built = census_build(bytes, scene, preset).expect("the scene builds");
            let runtime = &built.client.runtime;
            for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
                let named = mercs_sim::held_wake::HOLDS
                    .iter()
                    .any(|h| h.scene == scene && i32::from(h.group) == spec.group_index);
                if spec.group_index == i32::from(runtime.pilots[0].group)
                    || spec.objectives.len() < 3
                {
                    continue;
                }
                let table = spec.objectives[2].kind_mask;
                let kinds = runtime.kinds.get(star).and_then(|k| k.get(2)).copied();
                if named {
                    assert_eq!(
                        (table, kinds),
                        (kind::TIMED_ORDER_B, Some(kind::TIMED_ORDER_B)),
                        "{name} {scene} group {}: on sight",
                        spec.group_index
                    );
                }
            }
            println!("{name} {scene}: the named holds held as 0x400");
        }

        let mut built = census_build(bytes, "wol1scn1", preset).expect("wol1 builds");
        let runtime = &mut built.client.runtime;
        let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
        let (lancemate, at) =
            held_watch::lancemate_for(runtime, 1, &[1, 2, 3, 5, 6]).expect("a lancemate");
        held_watch::seat_lancemate(runtime, lancemate, at);
        let label = format!("wol1 {name} lancemate");
        let seen = held_watch::watch(
            runtime,
            &label,
            &[1, 2, 3],
            craft,
            &Pilot::StandsWithLancemate { lancemate, at },
            30_000,
            3_620,
        );
        held_watch::lowest_priority_with_a_lancemate(runtime, &seen, &label);

        let mut built = census_build(bytes, "wol1scn1", preset).expect("wol1 builds");
        let runtime = &mut built.client.runtime;
        let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
        let label = format!("wol1 {name} arrives");
        let seen = held_watch::watch(
            runtime,
            &label,
            &[1, 2, 3],
            craft,
            &Pilot::Answers {
                pace: 14.0,
                short: 5_000.0,
            },
            20_000,
            3_620,
        );
        held_watch::lowest_priority_on_arrival(runtime, &seen, &label);
    }
}
