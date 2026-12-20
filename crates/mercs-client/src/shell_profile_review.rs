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
    println!(
        "selftest: preview cost {width}x{height}, Instant Action's page, its preview turning ({})",
        if crate::remake::enabled() {
            "remade where a package is"
        } else {
            "the archive's"
        }
    );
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
        let started = std::time::Instant::now();
        let (paint, _) = host.run((width, height), |ctx| {
            screens::draw(ctx, &mut shell, &archive, &mut notice, &mut effect);
        });
        let laid = started.elapsed();
        let repainting = std::time::Instant::now();
        let changed = paint.paint_changed(old.as_ref(), &mut layer);
        let repainted = repainting.elapsed();
        if changed {
            revision = ui::next_revision();
        }
        old = Some(paint);
        h.begin_frame(palette::FIELD_BLACK.array()).unwrap();
        h.frame_boundary();
        let handing = std::time::Instant::now();
        h.screen(&layer, revision);
        let handed = handing.elapsed();
        h.present().unwrap();
        h.wait().unwrap();
        let new_picture = screens::bay_detail::pictures_shown() > pictures;
        if new_picture && first_picture.is_none() {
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
