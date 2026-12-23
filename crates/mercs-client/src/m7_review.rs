fn prepare_m7_review(shell: &mut Shell, archive: &Archive) {
    prepare_m6_review(shell, archive);
    shell.career.as_mut().unwrap().pending_salvage.clear();
    shell.career.as_mut().unwrap().unit_name = "M7 REVIEW FIXTURE".into();
    shell.contract =
        Some(mercs_campaign::progression::load_definition("bet1cam1", archive).unwrap());
    shell
        .career
        .as_mut()
        .unwrap()
        .deployment
        .depart("bet1cam1".into())
        .unwrap();
    shell.screen = mercs_shell::Screen::Briefing;
}

/// Actual event player and shell compositor, using only isolated review saves.
pub fn selftest_campaign_events(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let mut event_loop = crate::new_event_loop().unwrap();
    let mut window = None;
    for name in ["arrival", "story"] {
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join(format!("mercs-event-review-{}-{name}", std::process::id())),
        ));
        shell.form.unit_name = "Event review".into();
        shell.form.player_name = "Pilot".into();
        assert!(matches!(shell.found_company(&archive), Effect::Saved(_)));
        let expected = if name == "story" {
            shell.finish_cinematic();
            let contract = shell.contract.as_mut().unwrap();
            contract.campaign_type_selector = 4;
            contract.mission_pending = true;
            shell
                .career
                .as_mut()
                .unwrap()
                .deployment
                .depart(contract.definition.clone())
                .unwrap();
            shell.mission_returned(MissionReturn {
                aerotech_lost: None,
                launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
                pilots: Vec::new(),
                result: settled_success(0),
                handoff: CareerHandoff {
                    status: 1,
                    kills_first: 0,
                    kills_second: 0,
                },
                damage: vec![],
                recovery: vec![],
            });
            shell.continue_from_debrief(&archive);
            mercs_shell::Screen::StoryComplete
        } else {
            mercs_shell::Screen::Bridge
        };
        assert!(shell.cinematic().is_some());
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.movie_test_until = Some(Instant::now() + Duration::from_secs(120));
        front.movie_test_exit_screen = Some(expected);
        front.shot = Some(format!("event-{name}"));
        event_loop.run_app_on_screen(&mut front).unwrap();
        assert_eq!(front.shell.screen, expected);
        assert!(front.movie_test_mid_saved && front.presented > 0 && !front.refused);
        assert!(
            front.shell.notice.is_none() && front.notice.is_none(),
            "{:?} {:?}",
            front.shell.notice,
            front.notice
        );
        // Capture the settled destination as well as a decoded movie frame.
        front.movie_test_until = None;
        front.movie_test_exit_screen = None;
        front.shot = None;
        let room_expected = name == "arrival"
            && crate::shell_environment::scenes_enabled()
            && front.device.is_some();
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            front.budget = Some(front.frames + 60);
            front.repaint_due = true;
            event_loop.run_app_on_screen(&mut front).unwrap();
            if !room_expected || (front.world_ready && front.environment.review_stable()) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "Starport did not return after arrival: {:?}",
                front.environment.review_navigation()
            );
        }
        front.shot = Some(format!("event-{name}-destination"));
        front.write_shot();
        println!(
            "campaign-events: {name} decoded and reached {expected:?}; {} frames",
            front.presented
        );
        window = front.window.take();
    }
}
pub fn make_m7_review(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let root = PathBuf::from("out/m7-review-saves");
    if root.join("M7_review.mercs").exists() {
        println!("M7_review exists; left unchanged");
        return;
    }
    let store = SaveStore::new(root);
    let mut shell = Shell::new(store.clone());
    prepare_m7_review(&mut shell, &archive);
    let file = mercs_campaign::save::SaveFile::new(
        shell.career.take().unwrap(),
        shell.ruleset,
        shell.contract.take(),
    );
    println!(
        "M7 saved at {}",
        store.save("M7_review", &file).unwrap().display()
    );
}
/// The reading screens as the window draws them: the briefing's orders and
/// journal pages with the movie in its panel, a MercNet dispatch, and the
/// contract's text. Shots go to `MERCS_RENDER_OUT`.
pub fn selftest_reading_native(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let mut shell = Shell::new(SaveStore::new(
        std::env::temp_dir().join(format!("mercs-reading-native-{}", std::process::id())),
    ));
    prepare_m7_review(&mut shell, &archive);
    let player = shell.career.as_ref().unwrap().player().unwrap().name.clone();
    let contract = shell.contract.clone().unwrap();
    mercs_campaign::records::push_dispatch(
        &mut shell.career.as_mut().unwrap().records.dispatches,
        &contract,
        &player,
    );
    let mut event_loop = crate::new_event_loop().unwrap();
    let mut window = None;
    for name in [
        "reading-briefing-orders",
        "reading-briefing-journal",
        "reading-mercnet",
        "reading-contract",
    ] {
        match name {
            "reading-briefing-orders" => {
                shell.screen = mercs_shell::Screen::Briefing;
                shell.briefing_page(false);
            }
            "reading-briefing-journal" => {
                shell.screen = mercs_shell::Screen::Briefing;
                shell.briefing_page(true);
            }
            "reading-mercnet" => {
                shell.select_tab(mercs_shell::Tab::MercNet);
                let last = shell.dispatches().len().saturating_sub(1);
                shell.select_dispatch(last);
            }
            _ => {
                shell.select_tab(mercs_shell::Tab::Contracts);
            }
        }
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.budget = Some(24);
        front.shot = Some(name.into());
        event_loop.run_app_on_screen(&mut front).unwrap();
        assert!(front.presented > 0 && !front.refused);
        println!("reading {name}: {} presented", front.presented);
        window = front.window.take();
    }
}

pub fn selftest_m7_native(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let mut shell = Shell::new(SaveStore::new(std::env::temp_dir().join("mercs-m7-native")));
    prepare_m7_review(&mut shell, &archive);
    // **`MERCS_SELFTEST_BRIEFING=<definition>[,classic]`**: that definition's
    // briefing alone, with the clip it plays, under Enhanced or Classic.
    let only = std::env::var("MERCS_SELFTEST_BRIEFING").ok();
    if let Some(spec) = &only {
        let (definition, preset) = spec.split_once(',').unwrap_or((spec, "enhanced"));
        shell.contract =
            Some(mercs_campaign::progression::load_definition(definition, &archive).unwrap());
        let career = shell.career.as_mut().unwrap();
        career.deployment = Default::default();
        career.deployment.depart(definition.into()).unwrap();
        if preset.eq_ignore_ascii_case("classic") {
            shell.ruleset = mercs_campaign::ruleset::Ruleset::CLASSIC;
        }
        println!(
            "M7 {definition} under {preset}: the briefing plays {:?}",
            mercs_shell::shell::briefing_clip(shell.contract.as_ref().unwrap())
        );
    }
    let mut event_loop = crate::new_event_loop().unwrap();
    let mut window = None;
    for name in [
        "briefing-video",
        "letter-audio",
        "ending-video",
        "briefing-fallback",
    ] {
        if only.is_some() && name != "briefing-video" {
            continue;
        }
        shell.screen = mercs_shell::Screen::Briefing;
        if only.is_none() {
            shell.contract.as_mut().unwrap().presentation_names[0] = match name {
                "letter-audio" => "mletter",
                "briefing-fallback" => "iva5brf1",
                _ => "bet1brf1",
            }
            .into();
        }
        if name == "ending-video" {
            shell.screen = mercs_shell::Screen::Ending;
        }
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.movie_test_until =
            Some(std::time::Instant::now() + std::time::Duration::from_secs(65));
        front.shot = Some(name.into());
        event_loop.run_app_on_screen(&mut front).unwrap();
        println!(
            "M7 {name}: {}; {} presented{}",
            front.media.report(),
            front.presented,
            front.traffic()
        );
        assert!(front.media.completed() && front.presented > 0 && !front.refused);
        if name != "briefing-fallback" {
            assert!(front.media.successful(), "{}", front.media.report());
        }
        window = front.window.take();
    }
}
