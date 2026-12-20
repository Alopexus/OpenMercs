// **What the shell's Mech pictures cost**, measured before the hardware
// previews are built (their proposal's step 0). Two self-tests, both on a
// headless device at `MERCS_SHELL_REVIEW_WIDTH` x `MERCS_SHELL_REVIEW_HEIGHT`
// (1920 x 1080 by default), `MERCS_SELFTEST_SHELL_FRAMES` measured frames
// (600) after the page has settled. Under `MERCS_SELFTEST_PROFILE` each
// prints the GPU's own rows (`hardware::gpu_timer`), a line a row, as
// `profile: gpu row "<pass>" mean ...`.
//
// `--selftest-shell-profile`: the MechBay's close-up of the Hangar, the
// room's renderer drawing the Mech the page shows (`MERCS_REMAKE_REVIEW_CHASSIS`,
// the Timber Wolf by default; remade or the archive's by `MERCS_MECHS`).
// `MERCS_SELFTEST_SHELL_MECH=hidden` poses that Mech and leaves it undrawn,
// so its cost is the difference between two runs of one view.
//
// `--selftest-preview-cost`: Instant Action's page with its software
// preview turning, and what each new picture costs the main thread: the
// page laid out, the interface repainted where it changed
// (`UiPaint::paint_changed`) and its picture handed to the device
// (`Hardware::screen`), frames with a new picture apart from the rest.
// Under `MERCS_PREVIEW_STUDIO=on` the page's Mech is the preview studio's
// (ADR 0310), drawn by the device each frame: the same columns, and the
// frames the page asked for another pass of the toolkit.
//
// `--selftest-preview-studio-sheet`: stills for the owner's choice of the
// studio's look, under `MERCS_RENDER_OUT`: Instant Action's and the
// multiplayer page at 1920 x 1080, 2560 x 1440 and on the touch frame
// (2400 x 1080), over the title's live backdrop, each drawn three ways (the
// software preview, the studio's `rig` and its `bay`), for three Mechs
// (`MERCS_STUDIO_SHEET_MECHS`, chassis keys; `painted` is the first in a
// design's paint).
//
// Neither writes anything but its log, and one still under
// `MERCS_RENDER_OUT` where that is set.

/// The review's frame size and its measured frames.
fn shell_profile_size() -> (u32, u32, usize) {
    let width = std::env::var("MERCS_SHELL_REVIEW_WIDTH")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1920)
        .clamp(640, 5120);
    let height = std::env::var("MERCS_SHELL_REVIEW_HEIGHT")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(width * 9 / 16)
        .clamp(360, 2160);
    let frames = std::env::var("MERCS_SELFTEST_SHELL_FRAMES")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(600)
        .clamp(10, 100_000);
    (width, height, frames)
}

/// `mean m p95 p max x ms (n)` of `values`, milliseconds.
fn shell_profile_spread(values: &[f64]) -> String {
    if values.is_empty() {
        return "none".to_owned();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((0.95 * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    format!(
        "mean {:.3} p95 {:.3} max {:.3} ms ({})",
        sorted.iter().sum::<f64>() / sorted.len() as f64,
        sorted[rank - 1],
        sorted[sorted.len() - 1],
        sorted.len()
    )
}

/// The device's GPU rows, under the profile.
fn shell_profile_gpu_lines(h: &hardware::Hardware) {
    for line in h.gpu_timer_report() {
        println!("profile: gpu {line}");
    }
}

/// The frame as a still, where `MERCS_RENDER_OUT` names a folder.
fn shell_profile_still(h: &mut hardware::Hardware, name: &str) {
    let Some(out) = std::env::var_os("MERCS_RENDER_OUT").map(PathBuf::from) else {
        return;
    };
    let _ = std::fs::create_dir_all(&out);
    let frame = h.read_back().unwrap();
    let path = out.join(format!("{name}.png"));
    std::fs::write(
        &path,
        mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
    )
    .unwrap();
    println!("selftest: wrote {}", path.display());
}

/// `--selftest-shell-profile`: see the file's head.
pub fn selftest_shell_profile(bytes: Vec<u8>) {
    use crate::hardware::shell_world::scene::{Package, Scene};
    let archive = Archive::open(bytes).expect("archive");
    let (width, height, frames) = shell_profile_size();
    let saves = std::env::temp_dir().join(format!("mercs-shell-profile-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(saves.clone()));
    prepare_store_review(&mut shell, &archive);
    shell.screen = mercs_shell::Screen::Hangar;
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
    let chassis =
        std::env::var("MERCS_REMAKE_REVIEW_CHASSIS").unwrap_or_else(|_| "timbrwlf".to_owned());
    let mech = Arc::new(
        crate::hangar::MechPreview::build(archive.bytes(), &chassis)
            .unwrap_or_else(|| panic!("no chassis {chassis}")),
    );
    let hidden = std::env::var("MERCS_SELFTEST_SHELL_MECH").as_deref() == Ok("hidden");
    println!(
        "selftest: shell profile {width}x{height}, the MechBay's Hangar close-up, the {chassis} drawn from {}, {}",
        if mech.remade().is_some() {
            "its package"
        } else {
            "the archive"
        },
        if hidden {
            "posed and not drawn (MERCS_SELFTEST_SHELL_MECH=hidden)"
        } else {
            "drawn"
        }
    );
    let mut environment = crate::shell_environment::Environment::default();
    environment.scene = Some(
        Scene::upload(
            &h,
            Package::load(&crate::bundled::SHELL_ROOMS.root().join("mechbay/runtime")).unwrap(),
            0.,
        )
        .unwrap(),
    );
    environment.review_route("mechbay");
    environment.hide_mech = hidden;
    let mut layer = Framebuffer::new(width, height);
    let mut old = None;
    let mut cpu = Vec::new();
    let settle = std::time::Instant::now();
    let mut settled = None;
    let mut frame = 0usize;
    while settled.is_none_or(|at| frame < at + frames) {
        let started = std::time::Instant::now();
        let (paint, _) = host.run((width, height), |ctx| {
            environment.begin_ui(ctx, true);
            screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
            let key = egui::Id::new("shell-world-request");
            ctx.data_mut(|d| {
                if let Some(mut request) = d.get_temp::<crate::shell_environment::Request>(key) {
                    request.model = mech.clone();
                    d.insert_temp(key, request);
                }
            });
            environment.end_ui(ctx);
        });
        paint.paint_changed(old.as_ref(), &mut layer);
        old = Some(paint);
        h.begin_frame([0, 0, 0, 255]).unwrap();
        environment.render(&mut h).unwrap();
        h.frame_boundary();
        h.screen(&layer, ui::next_revision());
        h.present().unwrap();
        let recorded = started.elapsed().as_secs_f64() * 1000.;
        h.wait().unwrap();
        match settled {
            // The camera's pan to the close-up and the room's first frames
            // are not measured: two seconds, then the view settled.
            None if frame >= 30
                && settle.elapsed().as_secs_f64() > 2.
                && environment.review_stable() =>
            {
                settled = Some(frame + 1);
            }
            Some(_) => {
                h.gpu_timer_frame();
                cpu.push(recorded);
            }
            None => assert!(frame < 3000, "the view never settled"),
        }
        frame += 1;
    }
    let scene = environment.scene.as_ref().unwrap();
    assert!(scene.last_error.is_none(), "{:?}", scene.last_error);
    assert!(environment.request.is_some(), "no Mech on the stand");
    // The control: the Mech's own sections are in the picking target when it
    // is drawn, and none are when it is not.
    let selected = scene
        .world
        .read_ids(&h)
        .unwrap()
        .iter()
        .filter(|&&id| id < 8)
        .count();
    println!("selftest: the Mech's section pixels {selected}");
    if hidden {
        assert_eq!(selected, 0, "the hidden Mech was drawn");
    } else {
        assert!(selected > 500, "the Mech was not drawn: {selected}");
    }
    println!(
        "profile: shell frames, CPU to the last submission (the device's wait left out): {}",
        shell_profile_spread(&cpu)
    );
    shell_profile_gpu_lines(&h);
    shell_profile_still(
        &mut h,
        &format!(
            "shell-profile-{chassis}-{width}x{height}-{}",
            if hidden { "hidden" } else { "shown" }
        ),
    );
    let _ = std::fs::remove_dir_all(&saves);
    println!("selftest: ok");
}

/// `--selftest-preview-cost`: see the file's head.
pub fn selftest_preview_cost(bytes: Vec<u8>) {
    let (width, height, frames) = shell_profile_size();
    let archive = bind_random_catalog(
        Archive::open(bytes).expect("archive"),
        &std::env::var("MERCS_PRJ").unwrap_or_default(),
    );
    let saves = std::env::temp_dir().join(format!("mercs-preview-cost-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(saves.clone()));
    shell.open_instant_action_setup(&archive, 32202);
    assert!(shell.instant_action_open(), "Instant Action did not open");
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
    let mut studio = crate::preview_studio::Studio::default();
    let studio_on = studio.available();
    println!(
        "selftest: preview cost {width}x{height}, Instant Action's page, its preview turning ({}), {}",
        if crate::remake::enabled() {
            "remade where a package is"
        } else {
            "the archive's"
        },
        if studio_on {
            "drawn by the preview studio (MERCS_PREVIEW_STUDIO=on)"
        } else {
            "the software preview"
        }
    );
    let mut underlay = Framebuffer::new(1, 1);
    let mut underlay_revision = ui::next_revision();
    let mut asked = 0usize;
    let mut layer = Framebuffer::new(width, height);
    let mut old: Option<ui::UiPaint> = None;
    let mut revision = ui::next_revision();
    let mut notice = None;
    let mut effect = None;
    // Per measured frame: the layout, the repaint, the hand-over, and whether
    // a new picture came in and whether anything was repainted.
    let mut rows: Vec<(f64, f64, f64, bool, bool)> = Vec::new();
    let settle = std::time::Instant::now();
    let mut settled = None;
    let mut traffic = (0, 0);
    let mut frame = 0usize;
    let mut measured = std::time::Duration::ZERO;
    let mut first_picture = None;
    while settled.is_none_or(|at| frame < at + frames) {
        let pictures = screens::bay_detail::pictures_shown();
        let drawn = studio.drawn;
        let started = std::time::Instant::now();
        let (paint, run) = host.run((width, height), |ctx| {
            crate::preview_studio::set_active(ctx, studio_on);
            screens::draw(ctx, &mut shell, &archive, &mut notice, &mut effect);
        });
        studio.after_ui(host.context());
        let laid = started.elapsed();
        let repainting = std::time::Instant::now();
        let mut changed = paint.paint_changed(old.as_ref(), &mut layer);
        if paint.paint_underlay(old.as_ref(), &mut underlay) {
            underlay_revision = ui::next_revision();
            changed = true;
        }
        let repainted = repainting.elapsed();
        if changed {
            revision = ui::next_revision();
        }
        let lane = paint.studio_lane();
        old = Some(paint);
        h.begin_frame(palette::FIELD_BLACK.array()).unwrap();
        h.frame_boundary();
        if let Some(lane) = lane {
            assert!(
                studio.draw(&mut h, lane, &underlay, underlay_revision),
                "the studio would not draw: {:?}",
                studio.failed()
            );
        }
        let handing = std::time::Instant::now();
        h.screen(&layer, revision);
        let handed = handing.elapsed();
        h.present().unwrap();
        h.wait().unwrap();
        let new_picture = screens::bay_detail::pictures_shown() > pictures;
        if (new_picture || studio.drawn > drawn) && first_picture.is_none() {
            first_picture = Some(frame);
        }
        match settled {
            // The page's first pictures and its words writing themselves in
            // are not measured: four seconds and a picture in, then settled.
            None if first_picture.is_some() && settle.elapsed().as_secs_f64() > 4. => {
                settled = Some(frame + 1);
                traffic = h.screen_traffic();
            }
            Some(_) => {
                h.gpu_timer_frame();
                measured += started.elapsed();
                asked += usize::from(run.repaint_now);
                rows.push((
                    laid.as_secs_f64() * 1000.,
                    repainted.as_secs_f64() * 1000.,
                    handed.as_secs_f64() * 1000.,
                    new_picture,
                    changed,
                ));
            }
            None => assert!(frame < 6000, "no preview picture came in"),
        }
        frame += 1;
    }
    let (uploads, composites) = h.screen_traffic();
    let pictures = rows.iter().filter(|r| r.3).count();
    println!(
        "profile: preview cost: {} frames in {:.1} s, {pictures} new pictures ({:.1} a second), {} repainted, {} interface uploads over {} composites",
        rows.len(),
        measured.as_secs_f64(),
        pictures as f64 / measured.as_secs_f64().max(1e-9),
        rows.iter().filter(|r| r.4).count(),
        uploads - traffic.0,
        composites - traffic.1
    );
    println!(
        "profile: preview cost: the page asked for another pass on {asked} of {} frames; the studio drew {} frames{}",
        rows.len(),
        studio.drawn,
        if studio_on {
            format!(
                ", its device memory {:.1} MB",
                studio.device_bytes() as f64 / 1e6
            )
        } else {
            String::new()
        }
    );
    type Row = (f64, f64, f64, bool, bool);
    let classes = [
        "with a new picture",
        "repainted, no new picture",
        "nothing repainted",
    ];
    for (class, name) in classes.into_iter().enumerate() {
        let pick = |r: &Row| match class {
            0 => r.3,
            1 => !r.3 && r.4,
            _ => !r.3 && !r.4,
        };
        let chosen: Vec<&Row> = rows.iter().filter(|r| pick(r)).collect();
        let column =
            |at: usize| -> Vec<f64> { chosen.iter().map(|r| [r.0, r.1, r.2][at]).collect() };
        println!(
            "profile: preview cost, frames {name}: layout {}; repaint {}; hand-over {}",
            shell_profile_spread(&column(0)),
            shell_profile_spread(&column(1)),
            shell_profile_spread(&column(2))
        );
    }
    shell_profile_gpu_lines(&h);
    shell_profile_still(&mut h, &format!("preview-cost-{width}x{height}"));
    let _ = std::fs::remove_dir_all(&saves);
    println!("selftest: ok");
}

/// `--selftest-preview-studio-sheet`: see the file's head.
pub fn selftest_preview_studio_sheet(bytes: Vec<u8>) {
    let Some(out) = std::env::var_os("MERCS_RENDER_OUT").map(PathBuf::from) else {
        println!("selftest: set MERCS_RENDER_OUT to a folder for the stills");
        return;
    };
    let _ = std::fs::create_dir_all(&out);
    let archive = bind_random_catalog(
        Archive::open(bytes.clone()).expect("archive"),
        &std::env::var("MERCS_PRJ").unwrap_or_default(),
    );
    let mechs = std::env::var("MERCS_STUDIO_SHEET_MECHS")
        .unwrap_or_else(|_| "timbrwlf,atlas,painted".to_owned());
    let mechs: Vec<&str> = mechs.split(',').map(str::trim).collect();
    let first = mechs.first().copied().unwrap_or("timbrwlf");
    let saves = std::env::temp_dir().join(format!("mercs-studio-sheet-{}", std::process::id()));
    let turn = std::env::var("MERCS_STUDIO_SHEET_TURN")
        .ok()
        .and_then(|t| t.parse::<f64>().ok())
        .unwrap_or(std::f64::consts::PI + 0.75);
    for (frame, (width, height)) in [
        ("1920x1080", (1920u32, 1080u32)),
        ("2560x1440", (2560, 1440)),
        ("touch", (2400, 1080)),
    ] {
        let touch = frame == "touch";
        let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
        let mut title = crate::hardware::title_backdrop::Title::default();
        let waited = std::time::Instant::now();
        while !title.ready(&h, true) {
            assert!(
                waited.elapsed().as_secs() < 60,
                "the title's backdrop never went live"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        for page in ["ia", "mp"] {
            for &mech in &mechs {
                let chassis = if mech == "painted" { first } else { mech };
                for way in ["software", "rig", "bay"] {
                    let mut shell = Shell::new(SaveStore::new(saves.clone()));
                    let mut host = ui::UiHost::new();
                    if touch {
                        host.set_touch(true);
                        host.fit_touch_frame();
                    } else {
                        host.set_reference_height(1080.);
                    }
                    shell.open_instant_action_setup(&archive, 32202);
                    let setup = shell.instant_action.as_mut().expect("Instant Action");
                    let Some(index) = setup.roster.iter().position(|c| c.name == chassis) else {
                        println!("selftest: no {chassis} in Instant Action's roster");
                        continue;
                    };
                    setup.set_point(
                        0,
                        mercs_shell::instant_action::Point::Mech {
                            chassis: index,
                            variant: 0,
                        },
                    );
                    setup.select(0);
                    // A design kept from an earlier still's slot goes too.
                    screens::design_bay::forget(0);
                    screens::design_bay::review_close();
                    if mech == "painted" {
                        screens::design_bay::review(
                            shell.instant_action.as_ref().unwrap(),
                            &archive,
                            "applied-paint-a",
                        );
                    }
                    let code = shell
                        .instant_action
                        .as_ref()
                        .and_then(|p| p.configuration(p.point(0)).map(str::to_owned))
                        .unwrap_or_default();
                    if page == "mp" {
                        shell.close_instant_action();
                        crate::net_shell::with(|p| {
                            p.open = true;
                            p.mechs = vec![crate::net_shell::Offered {
                                configuration: code.clone(),
                                label: code.clone(),
                            }];
                            p.name = "Pilot".into();
                            p.address = "127.0.0.1".into();
                        });
                        // The network slot is kept between pages: a painted
                        // copy is put there, and taken away for the rest.
                        if mech == "painted" {
                            screens::design_bay::review_network_painted(&archive, &code);
                        } else {
                            screens::design_bay::review_network(&archive, None);
                        }
                    }
                    let mut studio = crate::preview_studio::Studio::default();
                    let on = way != "software";
                    studio.set_look(if way == "bay" {
                        crate::preview_studio::Look::Bay
                    } else {
                        crate::preview_studio::Look::Rig
                    });
                    let mut layer = Framebuffer::new(width, height);
                    let mut underlay = Framebuffer::new(1, 1);
                    let mut old: Option<ui::UiPaint> = None;
                    let started = std::time::Instant::now();
                    let mut last = None;
                    // The page's passes until its words have written in and
                    // the software preview's own picture is in (its worker
                    // makes it off the frame): four seconds, and at least
                    // two pictures where the software draws.
                    loop {
                        let pictures = screens::bay_detail::pictures_shown();
                        // The turn held where the sheet asks, every way alike.
                        screens::bay_detail::hold_preview_turn(host.context(), turn);
                        let (paint, _) = host.run((width, height), |ctx| {
                            crate::preview_studio::set_active(ctx, on);
                            ctx.data_mut(|d| {
                                d.insert_temp(egui::Id::new(screens::TITLE_LIVE), true)
                            });
                            screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                        });
                        studio.after_ui(host.context());
                        paint.paint_changed(old.as_ref(), &mut layer);
                        paint.paint_underlay(old.as_ref(), &mut underlay);
                        old = Some(paint);
                        if screens::bay_detail::pictures_shown() > pictures {
                            last = Some(std::time::Instant::now());
                        }
                        let done = started.elapsed().as_secs_f64() > 4.
                            && (on || last.is_some_and(|l| l.elapsed().as_secs_f64() > 0.5));
                        if done || started.elapsed().as_secs() > 30 {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(16));
                    }
                    h.begin_frame(palette::FIELD_BLACK.array()).unwrap();
                    title.render(&mut h, true).unwrap();
                    h.frame_boundary();
                    if let Some(lane) = old.as_ref().and_then(ui::UiPaint::studio_lane) {
                        assert!(
                            studio.draw(&mut h, lane, &underlay, ui::next_revision()),
                            "the studio would not draw: {:?}",
                            studio.failed()
                        );
                    }
                    h.screen(&layer, ui::next_revision());
                    h.present().unwrap();
                    h.wait().unwrap();
                    let still = h.read_back().unwrap();
                    let name = format!("studio-{page}-{frame}-{mech}-{way}.png");
                    std::fs::write(
                        out.join(&name),
                        mercs_render::png::encode_rgba(still.width, still.height, &still.colour),
                    )
                    .unwrap();
                    println!(
                        "selftest: wrote {name} ({}, lane {:?})",
                        if on {
                            format!("studio drew {}", studio.drawn)
                        } else {
                            "software".to_owned()
                        },
                        old.as_ref().and_then(ui::UiPaint::studio_lane)
                    );
                    crate::net_shell::with(|p| p.close());
                    screens::design_bay::review_close();
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&saves);
    println!("selftest: ok");
}

#[cfg(test)]
mod preview_studio_tests {
    use super::*;

    /// **Under the preview studio, Instant Action hands its Mech to the
    /// device** (ADR 0310), on the desktop and the touch frame: the page
    /// submits its Mech and marks its lane, makes no software picture, and
    /// once its words have written in asks for no further pass of the
    /// toolkit, the Mech turning on the device. With the studio not standing
    /// it draws its software preview as before, a turning one asking for a
    /// pass each frame: the control.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn instant_action_hands_its_mech_to_the_studio() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let archive = bind_random_catalog(
            Archive::open(std::fs::read(&path).expect("MW2.PRJ")).expect("archive"),
            &path,
        );
        let saves = std::env::temp_dir().join(format!("mercs-studio-test-{}", std::process::id()));
        for touch in [false, true] {
            let mut shell = Shell::new(SaveStore::new(saves.clone()));
            shell.open_instant_action_setup(&archive, 32202);
            let mut host = ui::UiHost::new();
            let size = if touch {
                host.set_touch(true);
                host.fit_touch_frame();
                (2400, 1080)
            } else {
                host.set_reference_height(1080.);
                (1920, 1080)
            };
            let mut pass = |host: &mut ui::UiHost, on: bool| {
                let (paint, run) = host.run(size, |ctx| {
                    crate::preview_studio::set_active(ctx, on);
                    screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                });
                (paint, run, crate::preview_studio::take(host.context()))
            };
            // The page's words write themselves in by the clock: passes
            // until the page asks for none, or ten seconds.
            let started = std::time::Instant::now();
            let pictures = screens::bay_detail::pictures_shown();
            let (paint, run, request) = loop {
                let (paint, run, request) = pass(&mut host, true);
                if !run.repaint_now || started.elapsed().as_secs() > 10 {
                    break (paint, run, request);
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            };
            let request = request.expect("the page handed its Mech to the studio");
            assert!(
                !run.repaint_now,
                "touch {touch}: the page still asks for passes to turn its Mech"
            );
            assert!(!request.turn.paused, "the Mech is not turning");
            let lane = paint.studio_lane().expect("the page marked its lane");
            assert!(lane[0] + lane[2] <= size.0 && lane[1] + lane[3] <= size.1);
            let scale = request.scale;
            assert!(
                ((request.rect.width() * scale).round() as u32).abs_diff(lane[2]) <= 1
                    || lane[0] == 0
                    || lane[0] + lane[2] == size.0,
                "the lane {lane:?} is not the page's {:?} at {scale}",
                request.rect
            );
            assert_eq!(
                screens::bay_detail::pictures_shown(),
                pictures,
                "touch {touch}: a software picture was made"
            );
            // The control: the software preview, asking for its turn.
            let (paint, run, request) = pass(&mut host, false);
            assert!(request.is_none() && paint.studio_lane().is_none());
            assert!(
                run.repaint_now,
                "touch {touch}: the software preview turns without a pass"
            );
        }
        let _ = std::fs::remove_dir_all(&saves);
    }
}
