use super::*;

#[test]
fn story_and_replacement_events_complete_skip_or_fail_without_trapping_the_shell() {
    use mercs_campaign::career::{Career, Mode};
    use mercs_campaign::progression::{AuthoredPerson, ResourceSource};
    struct NoSource;
    impl ResourceSource for NoSource {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn mek(&self, _: &str) -> Option<mercs_formats::mek::MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<AuthoredPerson> {
            None
        }
    }
    for story in [false, true] {
        for status in [
            "Video complete",
            "Video skipped",
            "Video unavailable: corrupt file",
        ] {
            let mut shell = mercs_shell::Shell::new(mercs_shell::saves::SaveStore::new(
                PathBuf::from("unused-event-test"),
            ));
            shell.career = Some(Career::new(Mode::MercenaryCommander, "s", "u", "p", 100));
            shell.contract = Some(test_contract());
            let (movie, destination) = if story {
                shell.contract.as_mut().unwrap().campaign_type_selector = 4;
                shell.career.as_mut().unwrap().deployment.result = Some(true);
                shell.continue_from_debrief(&NoSource);
                ("MEND", mercs_shell::Screen::StoryComplete)
            } else {
                shell.back();
                ("MPOORW", mercs_shell::Screen::Title)
            };
            assert_eq!(requested(&shell).as_deref(), Some(movie));
            let mut player = Player {
                key: Some(movie.into()),
                ended: true,
                status: status.into(),
                ..Default::default()
            };
            player.advance_shell(&mut shell);
            player.advance_shell(&mut shell);
            assert_eq!(shell.screen, destination);
            assert!(player.key.is_none());
            assert_eq!(
                shell.notice.is_some(),
                status.starts_with("Video unavailable")
            );
        }
    }
}

#[test]
fn event_completion_skip_and_failure_do_not_settle_commander_death() {
    use mercs_campaign::career::{Career, Mode};
    use mercs_shell::shell::{MissionReturn, PILOT_DEAD};
    use mercs_sim::result::{CareerHandoff, MissionResult};
    for status in [
        "Video complete",
        "Video skipped",
        "Video unavailable: missing file",
    ] {
        let mut shell = mercs_shell::Shell::new(mercs_shell::saves::SaveStore::new(PathBuf::from(
            "unused-fatal-movie-test",
        )));
        shell.career = Some(Career::new(Mode::MercenaryCommander, "s", "u", "p", 100));
        // Install an authored-shaped contract without any filesystem writes.
        shell.contract = Some(mercs_campaign::career::Contract {
            mission_pending: true,
            ..test_contract()
        });
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: 0,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status: PILOT_DEAD,
                kills_first: 0,
                kills_second: 0,
            },
            damage: vec![],
            recovery: vec![],
        });
        assert_eq!(requested(&shell).as_deref(), Some("MDEATH"));
        let mut player = Player {
            key: Some("MEJECT".into()),
            ended: true,
            status: status.into(),
            ..Default::default()
        };
        player.advance_shell(&mut shell);
        assert_eq!(shell.screen, mercs_shell::Screen::Cinematic);
        player.key = Some("MDEATH".into());
        player.advance_shell(&mut shell);
        player.advance_shell(&mut shell);
        assert_eq!(shell.screen, mercs_shell::Screen::Title);
        assert!(shell.career.is_none() && shell.debrief.is_none());
        assert!(player.key.is_none() && player.worker.is_none() && player.sound.is_none());
        assert_eq!(
            shell.notice.is_some(),
            status.starts_with("Video unavailable")
        );
    }
}

fn test_contract() -> mercs_campaign::career::Contract {
    use mercs_campaign::progression::{self, ResourceSource};
    struct Source;
    impl ResourceSource for Source {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            Some(mercs_formats::campaign::Definition {
                header: Some(mercs_formats::campaign::Header {
                    campaign_type_selector: 2,
                    campaign_year: 3050,
                    scalar_126: 0,
                    scenario: "test".into(),
                    presentation_names: Default::default(),
                    award_a: 0,
                    award_b: 0,
                    expense_period_multiplier: 0,
                    objective_rates: [0; 3],
                }),
                ..Default::default()
            })
        }
        fn mek(&self, _: &str) -> Option<mercs_formats::mek::MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }
    progression::load_definition("test", &Source).unwrap()
}

#[test]
fn playing_and_paused_movies_stretch_to_the_resized_viewport_and_release_on_skip() {
    let context = egui::Context::default();
    let texture = context.load_texture(
        "fullscreen-test",
        egui::ColorImage::filled([320, 200], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    for size in [
        egui::vec2(960., 600.),
        egui::vec2(1920., 1080.),
        egui::vec2(1024., 768.),
    ] {
        for paused in [false, true] {
            let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            assert_eq!(movie_rect(viewport, texture.size_vec2(), false), viewport);
            context.data_mut(|d| {
                d.insert_temp(
                    egui::Id::new("movie-view"),
                    View {
                        texture: Some(texture.clone()),
                        presenting: true,
                        paused,
                        duration: 12.,
                        ..Default::default()
                    },
                )
            });
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| {
                    assert!(draw_fullscreen(ctx));
                },
            );
            let (allocated, picture) = context
                .data(|d| d.get_temp::<(egui::Rect, egui::Rect)>(egui::Id::new("movie-picture")))
                .unwrap();
            assert_eq!(
                allocated, viewport,
                "no panel margin or controls may shrink the picture"
            );
            assert_eq!(
                picture,
                movie_rect(
                    viewport,
                    texture.size_vec2(),
                    std::env::var("MERCS_FMV_ASPECT").as_deref() == Ok("original")
                )
            );
        }
    }
    context.data_mut(|d| {
        d.insert_temp(
            egui::Id::new("movie-view"),
            View {
                ended: true,
                ..Default::default()
            },
        )
    });
    let _ = context.run(Default::default(), |ctx| assert!(!draw_fullscreen(ctx)));
}

#[test]
#[ignore = "needs original SMK directory adjacent to MERCS_PRJ"]
fn event_movie_frames_render_across_the_whole_window() {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/fmv-review");
    std::fs::create_dir_all(&out).unwrap();
    for name in ["MDEATH", "MEJECT", "MTO", "MLAND", "MPOORW", "BET1BRF1"] {
        let worker = Worker::open(&native::resolve(&root(), name).unwrap()).unwrap();
        let mut info = None;
        let mut frame = None;
        let mut count = 0;
        loop {
            match worker.wait().unwrap() {
                Event::Info(i) => info = Some(i),
                Event::Frame(f) => {
                    count += 1;
                    frame = Some(f);
                    if count == 45 {
                        break;
                    }
                }
                Event::End => break,
                Event::Error(e) => panic!("{name}: {e}"),
            }
        }
        let info = info.unwrap();
        let frame = frame.unwrap();
        let rgba: Vec<_> = frame
            .indices
            .iter()
            .flat_map(|&p| {
                let p = usize::from(p) * 3;
                [
                    frame.palette[p],
                    frame.palette[p + 1],
                    frame.palette[p + 2],
                    255,
                ]
            })
            .collect();
        for (width, height) in [(960, 600), (1920, 1080)] {
            let mut host = crate::ui::UiHost::new();
            let mut layer = mercs_render::raster::Framebuffer::new(width, height);
            for _ in 0..2 {
                let (paint, _) = host.run((width, height), |ctx| {
                    let texture = ctx.load_texture(
                        "movie-review",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [info.width as usize, info.height as usize],
                            &rgba,
                        ),
                        egui::TextureOptions::LINEAR,
                    );
                    ctx.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new("movie-view"),
                            View {
                                texture: Some(texture),
                                presenting: true,
                                position: 3.,
                                duration: f64::from(info.frames) * f64::from(info.micros) / 1e6,
                                ..Default::default()
                            },
                        );
                        d.insert_temp(egui::Id::new("movie-last-motion"), -10.0f64);
                    });
                    assert!(draw_fullscreen(ctx));
                });
                paint.paint(&mut layer);
            }
            std::fs::write(
                out.join(format!("{name}-{width}.png")),
                mercs_render::png::encode_rgba(width, height, &layer.colour),
            )
            .unwrap();
        }
    }
}

/// **The briefing's player asks for the clip the briefing names**, with
/// Sigurd's first Commander mission corrected: `SIG1CAM1` names `NODATA` and
/// the player asks for its scene's own `SIG1BRF1`. Another mission that names
/// `NODATA` still asks for it, and a `SIG1CAM1` of another edition that names
/// something else is left alone.
#[test]
fn sig1cam1s_briefing_asks_for_its_scenes_own_clip() {
    let mut shell = mercs_shell::Shell::new(mercs_shell::saves::SaveStore::new(PathBuf::from(
        "unused-briefing-clip-test",
    )));
    shell.screen = mercs_shell::Screen::Briefing;
    for (definition, named, wanted) in [
        ("sig1cam1", "NODATA", "sig1brf1"),
        ("SIG1CAM1", "nodata", "sig1brf1"),
        ("sig2cam1", "NODATA", "NODATA"),
        ("masccam1", "nodata", "nodata"),
        ("sig1cam1", "sig1alt", "sig1alt"),
        ("bet1cam1", "bet1brf1", "bet1brf1"),
    ] {
        let mut contract = test_contract();
        contract.definition = definition.into();
        contract.presentation_names[0] = named.into();
        shell.contract = Some(contract);
        assert_eq!(
            requested(&shell).as_deref(),
            Some(wanted),
            "{definition} naming {named}"
        );
    }
}

#[test]
fn takeoff_skip_failure_and_stale_completion_never_recommit_departure() {
    use mercs_campaign::{
        career::{Career, Mode},
        deployment::Deployment,
    };
    let mut shell = mercs_shell::Shell::new(mercs_shell::saves::SaveStore::new(PathBuf::from(
        "unused-takeoff-test",
    )));
    let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 123);
    career.deployment = Deployment {
        serial: 7,
        root: Some("ROOT".into()),
        ..Default::default()
    };
    shell.career = Some(career);
    let before = shell.career.clone();
    let mut player = Player {
        key: Some("OTHER".into()),
        ended: true,
        ..Default::default()
    };
    shell.screen = mercs_shell::Screen::Takeoff;
    player.advance_shell(&mut shell);
    assert_eq!(
        shell.screen,
        mercs_shell::Screen::Takeoff,
        "obsolete movie completion is ignored"
    );
    for status in ["Video skipped", "Video unavailable", "Video complete"] {
        shell.screen = mercs_shell::Screen::Takeoff;
        player = Player {
            key: Some("MTO".into()),
            ended: true,
            status: status.into(),
            ..Default::default()
        };
        player.advance_shell(&mut shell);
        player.advance_shell(&mut shell);
        assert_eq!(shell.screen, mercs_shell::Screen::Bridge);
        assert_eq!(shell.career, before);
        assert!(player.worker.is_none() && player.sound.is_none());
    }
}

fn synthetic(ring: bool) -> Vec<u8> {
    let count = 2 + usize::from(ring);
    let mut b = vec![0; 104];
    b[..4].copy_from_slice(b"SMK2");
    let mut word = |offset: usize, n: u32| b[offset..offset + 4].copy_from_slice(&n.to_le_bytes());
    word(4, 4);
    word(8, 4);
    word(12, 2);
    word(16, (-1000i32) as u32);
    word(20, u32::from(ring));
    word(24, 4);
    word(52, 1);
    word(72, 0x40001f40);
    for _ in 0..count {
        b.extend(20u32.to_le_bytes());
    }
    b.extend(vec![3; count]);
    b.push(0); // four omitted zero trees
    for frame in 0..count {
        b.extend([
            2,
            if frame == 0 { 63 } else { 0 },
            if frame == 0 { 0 } else { 63 },
            0,
            255,
            254,
            0,
            0,
        ]);
        b.extend(8u32.to_le_bytes());
        b.extend([0, 64, 128, 255]);
        b.extend([0; 4]);
    }
    b
}
fn fixture(name: &str, bytes: &[u8]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("mercs-m7-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}
#[test]
fn synthetic_palettes_pcm_and_ring_are_exact_and_bounded() {
    for ring in [false, true] {
        let path = fixture(
            if ring { "ring.smk" } else { "plain.smk" },
            &synthetic(ring),
        );
        let worker = Worker::open(&path).unwrap();
        let Event::Info(i) = worker.wait().unwrap() else {
            panic!("metadata")
        };
        assert_eq!(i.frames, 2);
        assert_eq!(i.audio[0], [8000, 1, 8]);
        for index in 0..2 {
            let Event::Frame(f) = worker.wait().unwrap() else {
                panic!("frame")
            };
            assert_eq!(
                &f.palette[..3],
                if index == 0 {
                    &[255, 0, 0]
                } else {
                    &[0, 255, 0]
                }
            );
            assert_eq!(f.indices, vec![0; 16]);
            assert_eq!(f.audio[0], [0, 64, 128, 255]);
        }
        assert!(matches!(worker.wait().unwrap(), Event::End));
    }
}
#[test]
fn malformed_native_inputs_fail_without_taking_down_the_host() {
    let valid = synthetic(false);
    let mut cases = vec![
        vec![0; 104],
        valid[..104].to_vec(),
        valid[..valid.len() - 1].to_vec(),
    ];
    for offset in [4, 8, 12, 20, 24, 52, 72, 104] {
        let mut b = valid.clone();
        b[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        cases.push(b);
    }
    for (index, b) in cases.iter().enumerate() {
        let path = fixture(&format!("invalid-{index}.smk"), b);
        let worker = Worker::open(&path).unwrap();
        assert!(
            matches!(worker.wait().unwrap(), Event::Error(_)),
            "case {index}"
        );
    }
}
#[test]
fn pause_resume_skip_and_screen_change_preserve_the_clock_and_clear_playback() {
    let context = egui::Context::default();
    let mut player = Player {
        start: Some(Instant::now() - Duration::from_secs(4)),
        ..Player::default()
    };
    context.data_mut(|d| d.insert_temp(egui::Id::new("movie-command"), Command::Pause));
    player.commands(&context);
    let at = player.elapsed();
    assert!((3.9..4.1).contains(&at));
    assert!(player.pause.is_some());
    player.pause = Some(Instant::now() - Duration::from_secs(2));
    context.data_mut(|d| d.insert_temp(egui::Id::new("movie-command"), Command::Pause));
    player.commands(&context);
    assert!(player.held >= Duration::from_secs(2));
    context.data_mut(|d| d.insert_temp(egui::Id::new("movie-command"), Command::Skip));
    player.commands(&context);
    assert!(player.completed());
    assert!(player.sound.is_none());
    player.key = Some("synthetic".into());
    player.sync(None);
    assert!(player.key.is_none());
    assert!(player.worker.is_none());
}
#[test]
fn playback_policies_hold_the_endpoint_and_only_loop_explicitly() {
    let mut player = Player {
        policy: Some(Policy::Once),
        ..Player::default()
    };
    player.finish();
    assert!(player.completed());
    assert_eq!(player.policy, Some(Policy::Hold));
    player.policy = Some(Policy::Loop);
    player.path = Some(fixture("loop.smk", &synthetic(true)));
    player.finish();
    assert!(!player.completed());
    assert!(player.worker.is_some());
}
#[test]
fn malformed_helper_metadata_is_bounded() {
    assert!(native::info(&mut &b"nope"[..]).is_err());
    let mut bytes = b"OMV1".to_vec();
    for n in [u32::MAX, 4, 1, 66660, 0] {
        bytes.extend(n.to_le_bytes());
    }
    assert!(native::info(&mut &bytes[..]).is_err());
    assert!(native::resolve(std::path::Path::new("."), "../escape").is_err());
}

#[test]
fn alias_resolution_is_case_insensitive_and_rejects_conflicting_copies() {
    let a = fixture("Alias.SMK", &synthetic(false));
    let b = fixture("alias-copy.SMK", &synthetic(false));
    assert_eq!(native::resolve(a.parent().unwrap(), "aLIas").unwrap(), a);
    assert!(native::choose_alias(vec![a.clone(), b.clone()]).is_ok());
    std::fs::write(&b, b"different").unwrap();
    assert!(native::choose_alias(vec![a, b]).is_err());
}

#[test]
fn playback_buttons_receive_real_pointer_events() {
    check_playback_buttons(false);
}

#[test]
fn fullscreen_overlay_buttons_receive_real_pointer_events() {
    check_playback_buttons(true);
}

fn check_playback_buttons(fullscreen: bool) {
    let context = egui::Context::default();
    crate::ui::install_theme(&context);
    let mut player = Player {
        key: Some("buttons".into()),
        path: Some(fixture("buttons.smk", &synthetic(false))),
        info: Some(Info {
            width: 320,
            height: 200,
            frames: 2,
            micros: 10000,
            scale: 0,
            audio: [[0; 3]; 7],
        }),
        ..Player::default()
    };
    let draw_frame = |player: &mut Player, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(960.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let _ = context.run(input, |context| {
            player.publish(context);
            if !fullscreen || !draw_fullscreen(context) {
                egui::CentralPanel::default().show(context, |ui| super::draw(ui, 320.0));
            }
        });
        player.commands(&context);
    };
    for title in ["PAUSE", "RESUME", "SKIP VIDEO", "REPLAY"] {
        // Anchored overlay areas take a sizing pass before their final position.
        for _ in 0..3 {
            draw_frame(&mut player, Vec::new());
        }
        let rect = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("movie-action", title))))
            .unwrap();
        for pressed in [true, false] {
            draw_frame(
                &mut player,
                vec![
                    egui::Event::PointerMoved(rect.center()),
                    egui::Event::PointerButton {
                        pos: rect.center(),
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        match title {
            "PAUSE" => assert!(player.pause.is_some()),
            "RESUME" => assert!(player.pause.is_none()),
            "SKIP VIDEO" => assert!(player.completed()),
            "REPLAY" => assert!(player.worker.is_some()),
            _ => unreachable!(),
        }
    }
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn authored_briefing_orders_and_missing_video_fallback_use_actual_references() {
    use mercs_campaign::progression::ResourceSource;
    let archive =
        mercs_shell::Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap())
            .unwrap();
    let contract = mercs_campaign::progression::load_definition("bet1cam1", &archive).unwrap();
    assert_eq!(contract.presentation_names[0], "bet1brf1");
    let orders = archive
        .briefing_orders(&contract.presentation_names[0])
        .unwrap();
    assert!(orders.contains("Novastar"));
    assert!(archive.briefing_orders("iva5brf1").is_some());
    assert!(native::resolve(&root(), "iva5brf1").is_err());
    assert_eq!(
        mercs_shell::shell::authored_text("Pilot \\p\\nOrders", "Kell"),
        "Pilot Kell Orders"
    );
    let group = mercs_formats::prj_directory::parse_group(archive.bytes(), "BWD").unwrap();
    let mut orders = 0;
    let mut movies = 0;
    for symbol in group.symbols {
        if symbol.name.to_ascii_lowercase().contains("brf")
            && archive.briefing_orders(&symbol.name).is_some()
        {
            orders += 1;
            movies += usize::from(native::resolve(&root(), &symbol.name).is_ok());
        }
    }
    assert_eq!((orders, movies), (68, 58));
}

/// Every scene a campaign definition flies has both debrief texts on file
/// (`0x1001C6EA`'s name: the scene's stem plus `dbfs` or `dbff`), and every
/// debrief text lays out as a report headed MISSION ..., the objectives
/// table where it says `\q`, and the news after `\s`. The totals are B16's
/// census of 2026-10-24: 67 stems flown by a definition (14 definitions
/// name scenes the archive lacks), 136 texts under 68 stems, 134 with a
/// `\q` as authored (`bet4dbff` and `big1dbfs` carry none) and 136 with
/// B16b's correction (`debrief::TABLE_REPAIRS`), and 134 with news
/// (`sig4`'s two have none). A random contract's two texts are the shell's,
/// and print its award.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn every_debrief_lays_out_its_report_and_its_news() {
    use mercs_campaign::authored::{self, Block, Names};
    use mercs_campaign::debrief;
    use mercs_campaign::progression::ResourceSource;
    let path = std::env::var("MERCS_PRJ").unwrap();
    let archive = crate::campaign::bind_random_catalog(
        mercs_shell::Archive::open(std::fs::read(&path).unwrap()).unwrap(),
        &path,
    );
    let names = Names {
        player: "Kell",
        company: "Long March",
    };
    let group = mercs_formats::prj_directory::parse_group(archive.bytes(), "BWD").unwrap();
    let mut stems = std::collections::BTreeSet::new();
    let mut unflyable = std::collections::BTreeSet::new();
    for symbol in &group.symbols {
        let Some(scenario) = archive
            .definition(&symbol.name)
            .and_then(|d| d.header)
            .map(|h| h.scenario)
        else {
            continue;
        };
        // The random definitions' scenes are generated (`ranNscn1`); a
        // definition whose scene is not in the archive is never flown.
        if scenario.to_ascii_lowercase().starts_with("ran") {
            continue;
        }
        if archive.has_scene(&scenario) {
            stems.insert(debrief::text_name(&scenario, true)[..4].to_owned());
        } else {
            unflyable.insert(format!("{} {scenario}", symbol.name));
        }
    }
    println!("definitions whose scene is not in the archive: {unflyable:?}");
    // Every scene a definition flies has both texts on file.
    for stem in &stems {
        for success in [true, false] {
            let name = debrief::text_name(&format!("{stem}scn1"), success);
            assert!(
                archive.briefing_orders(&name).is_some(),
                "{name} is not on file"
            );
        }
    }
    // Every debrief text in the archive lays out.
    let mut unreached = Vec::new();
    let (mut texts, mut tables, mut news, mut heads) = (0, 0, 0, 0);
    let mut corrected = 0;
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if !(name.ends_with("dbfs") || name.ends_with("dbff")) {
            continue;
        }
        if !stems.contains(&name[..4]) {
            unreached.push(name.clone());
        }
        let raw = archive
            .briefing_orders(&name)
            .unwrap_or_else(|| panic!("{name} has no ORDR"));
        texts += 1;
        assert!(!raw.contains('\u{FFFD}'), "{name}: decoded as Windows-1252");
        let (report, page) = authored::debrief(&raw, names);
        heads += usize::from(
            matches!(report.first(), Some(Block::Title(t)) if t.starts_with("MISSION")),
        );
        let count = report.iter().filter(|b| **b == Block::Table).count();
        assert!(count <= 1, "{name}: {count} tables");
        tables += count;
        let (report, _) = authored::debrief(
            &debrief::with_table(&name, raw.clone(), debrief::DebriefTable::Corrected),
            names,
        );
        let count = report.iter().filter(|b| **b == Block::Table).count();
        assert_eq!(count, 1, "{name}: corrected, {count} tables");
        if debrief::TABLE_REPAIRS.contains(&name.as_str()) {
            // After the letter, at the end of the first page, as most of
            // its siblings carry it.
            assert_eq!(report.last(), Some(&Block::Table), "{name}");
            assert!(report.len() >= 4, "{name}: {report:?}");
        }
        corrected += count;
        news += usize::from(page.is_some());
        assert!(
            !report
                .iter()
                .chain(page.iter().flatten())
                .any(|b| authored::plain(std::slice::from_ref(b)).contains("\\q")),
            "{name}: a \\q leaked"
        );
    }
    unreached.sort();
    println!("debrief texts no definition's scene reaches: {unreached:?}");
    assert_eq!(
        (stems.len(), texts, heads, tables, corrected, news),
        (67, 136, 136, 134, 136, 134)
    );
    if let Some(catalog) = archive.random_catalog() {
        for success in [true, false] {
            let raw = debrief::random_text(catalog, success, 2_000_000).unwrap();
            let (report, page) = authored::debrief(&raw, names);
            assert!(matches!(&report[0], Block::Title(t) if t.starts_with("MISSION")));
            assert_eq!(report.last(), Some(&Block::Table));
            assert_eq!(page, None);
            assert_eq!(raw.contains("2,000,000"), success);
        }
    } else {
        println!("MW2SHELL.DLL is not beside MERCS_PRJ: the random texts are unchecked");
    }
}

/// Every briefing's text lays out as orders with objectives and a
/// *MechWarrior's Campaign Journal*: 64 split at `\s`, four at the heading.
/// The totals are the census of 2026-09-23.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn every_briefing_lays_out_its_orders_and_its_journal() {
    use mercs_campaign::authored::{self, Block, Names};
    use mercs_campaign::progression::ResourceSource;
    let archive =
        mercs_shell::Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap())
            .unwrap();
    let names = Names {
        player: "Kell",
        company: "Long March",
    };
    let group = mercs_formats::prj_directory::parse_group(archive.bytes(), "BWD").unwrap();
    let (mut briefings, mut breaks, mut dates, mut objectives) = (0, 0, 0, 0);
    for symbol in group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(raw) = archive
            .briefing_orders(&name)
            .filter(|_| name.contains("brf"))
        else {
            continue;
        };
        briefings += 1;
        breaks += usize::from(raw.contains("\\s"));
        assert!(!raw.contains('\u{FFFD}'), "{name}: decoded as Windows-1252");
        let (orders, journal) = authored::briefing(&raw, names);
        let journal = journal.unwrap_or_else(|| panic!("{name} has no journal"));
        assert!(
            matches!(&journal[0], Block::Heading(t) if t == "MechWarrior's Campaign Journal"),
            "{name}: {:?}",
            journal[0]
        );
        let count = orders
            .iter()
            .filter(|b| matches!(b, Block::Objective { .. }))
            .count();
        assert!(count > 0, "{name} has no objectives");
        objectives += count;
        dates += journal
            .iter()
            .filter(|b| matches!(b, Block::Dateline(_)))
            .count();
        assert!(
            !orders
                .iter()
                .chain(&journal)
                .any(|b| authored::plain(std::slice::from_ref(b)).contains("\\s")),
            "{name}: a page break leaked"
        );
    }
    assert_eq!((briefings, breaks, dates, objectives), (68, 64, 127, 141));
}
#[test]
#[ignore = "needs original SMK directory adjacent to MERCS_PRJ"]
fn native_smacker_corpus_finishes_all_declared_frames() {
    let mut paths: Vec<_> = std::fs::read_dir(root())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("smk")))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 185);
    let mut total = 0;
    let mut audio = 0;
    for path in paths {
        let worker = Worker::open(&path).unwrap();
        let mut expected = 0;
        let mut frames = 0;
        loop {
            match worker.wait().unwrap() {
                Event::Info(i) => {
                    expected = i.frames;
                    audio += i.audio.iter().filter(|a| a[0] > 0).count();
                }
                Event::Frame(_) => frames += 1,
                Event::End => break,
                Event::Error(e) => panic!("{}: {e}", path.display()),
            }
        }
        assert_eq!(frames, expected);
        total += frames;
        println!("SMK {}: {frames} frames", path.display());
    }
    println!("SMK census: 185 clips, {total} frames, {audio} audio tracks");
    assert_eq!(audio, 68);
}
