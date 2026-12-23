// Local integration evidence. Uses isolated saves and the owner's local archive.
// Written to `MERCS_RENDER_OUT` where it is set (a packaged build's check,
// `tools/check-client-package.ps1`, B15), else the build tree's
// `out/shell-integration`.
pub fn selftest_shell_deployment(bytes: Vec<u8>) {
    use mercs_shell::Screen;
    let archive = Archive::open(bytes).expect("archive");
    let out = std::env::var_os("MERCS_RENDER_OUT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            crate::bundled::review_output("shell-integration")
        });
    std::fs::create_dir_all(&out).unwrap();
    let width = std::env::var("MERCS_SHELL_REVIEW_WIDTH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1920u32);
    let height = std::env::var("MERCS_SHELL_REVIEW_HEIGHT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(width * 9 / 16);
    let mut shell = Shell::new(SaveStore::new(out.join("isolated-saves")));
    prepare_store_review(&mut shell, &archive);
    shell.career.as_mut().unwrap().unit_name = "SHELL INTEGRATION REVIEW".into();
    shell
        .store()
        .save(
            "Docked",
            &mercs_campaign::save::SaveFile::new(
                shell.career.clone().unwrap(),
                shell.ruleset,
                shell.contract.clone(),
            ),
        )
        .unwrap();
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
    let mut environment = crate::shell_environment::Environment::default();
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let mut evidence = vec![];
    let fallback = std::env::var("MERCS_SHELL_REVIEW_MISSING_SCENES").as_deref() == Ok("1");
    for deployed in [false, true] {
        if deployed {
            if shell.contract_to_choose() {
                shell.select_offer(0);
            }
            shell.accept_offer(&archive);
            assert_eq!(shell.screen, Screen::Departure);
            assert!(
                matches!(shell.depart(&archive), Effect::Saved(_)),
                "{:?}",
                shell.notice
            );
            shell
                .store()
                .save(
                    "Deployed",
                    &mercs_campaign::save::SaveFile::new(
                        shell.career.clone().unwrap(),
                        shell.ruleset,
                        shell.contract.clone(),
                    ),
                )
                .unwrap();
            // Play the actual bound original MTO once, through the existing native
            // helper/audio player. A smaller review run need not repeat the movie.
            if width == 1920 && !fallback {
                let mut media = crate::media::Player::default();
                media.sync(crate::media::requested(&shell));
                let deadline = std::time::Instant::now();
                let mut captured = false;
                loop {
                    let (paint, _) = host.run((width, height), |ctx| {
                        media.publish(ctx);
                        screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                    });
                    if !captured && media.playback_seconds() > 4. {
                        let mut layer = Framebuffer::new(width, height);
                        paint.paint_changed(None, &mut layer);
                        std::fs::write(
                            out.join("takeoff-native.png"),
                            mercs_render::png::encode_rgba(width, height, &layer.colour),
                        )
                        .unwrap();
                        captured = true;
                    }
                    if media.completed() {
                        break;
                    }
                    assert!(deadline.elapsed().as_secs() < 40, "takeoff stalled");
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
                evidence.push(serde_json::json!({"takeoff":media.report(),"successful":media.successful(),"captured":captured}));
                media.advance_shell(&mut shell);
            } else {
                shell.finish_takeoff();
            }
            assert_eq!(shell.screen, Screen::Bridge);
        }
        for screen in [
            Screen::Bridge,
            Screen::Contracts,
            Screen::Store,
            Screen::Personnel,
            Screen::Hangar,
            Screen::MechLab,
            Screen::Repair,
            Screen::Options,
            Screen::SaveLoad,
        ] {
            if let Some(tab) = screen.tab() {
                shell.select_tab(tab);
            } else if screen == Screen::Options {
                shell.open_options();
            } else {
                shell.open_saves();
            }
            if screen == Screen::Hangar {
                shell.select_bay(BayList::Owned);
            }
            let start = std::time::Instant::now();
            let mut stable = 0;
            let mut render_ms = vec![];
            let mut layer = Framebuffer::new(width, height);
            let mut old = None;
            let mut revision = ui::next_revision();
            loop {
                let ready = environment.prepare(&h, shell.screen, shell.deployed());
                let (paint, _) = host.run((width, height), |ctx| {
                    environment.begin_ui(ctx, ready);
                    screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                    environment.end_ui(ctx);
                });
                if paint.paint_changed(old.as_ref(), &mut layer) {
                    revision = ui::next_revision();
                }
                old = Some(paint);
                let tick = std::time::Instant::now();
                h.begin_frame([0, 0, 0, 255]).unwrap();
                if ready {
                    environment.render(&mut h).unwrap();
                }
                h.frame_boundary();
                h.screen(&layer, revision);
                h.present().unwrap();
                h.wait().unwrap();
                if (!fallback && ready && environment.review_stable())
                    || (fallback && environment.error.is_some())
                {
                    stable += 1;
                    render_ms.push(tick.elapsed().as_secs_f64() * 1000.);
                }
                if stable >= 12 {
                    break;
                }
                assert!(
                    start.elapsed().as_secs() < 60,
                    "route {screen:?} failed: {:?}",
                    environment.error
                );
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let capture = h.read_back().unwrap();
            let name = format!(
                "{}{}-{screen:?}-{width}x{height}.png",
                if fallback { "fallback-" } else { "" },
                if deployed { "deployed" } else { "docked" }
            );
            std::fs::write(
                out.join(&name),
                mercs_render::png::encode_rgba(width, height, &capture.colour),
            )
            .unwrap();
            evidence.push(serde_json::json!({"capture":name,"scene":environment.scene.as_ref().map(|s| &s.manifest.scene),"route_seconds":start.elapsed().as_secs_f64(),"render_mean_ms":render_ms.iter().sum::<f64>() / render_ms.len() as f64,"deployed":shell.deployed(),"screen":format!("{screen:?}")}));
            println!("deployment review: {name}");
        }
    }
    std::fs::write(
        out.join(format!(
            "{}review-{width}x{height}.json",
            if fallback { "fallback-" } else { "" }
        )),
        serde_json::to_vec_pretty(&evidence).unwrap(),
    )
    .unwrap();
}
