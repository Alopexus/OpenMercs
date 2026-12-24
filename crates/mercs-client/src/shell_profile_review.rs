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
// By default the page's Mech is the preview studio's (ADR 0310), drawn by
// the device each frame: the same columns, and the frames the page asked for
// another pass of the toolkit; `MERCS_PREVIEW_STUDIO=off` measures the
// software preview.
// `MERCS_PREVIEW_COST_PAGE` names another page: the bay's fallbacks with
// no room, `hangar`, `repair` (its Mech worn), `mechlab` (turned as a slow
// drag would) and `touchbay` (the touch Hangar's lane).
//
// `--selftest-preview-studio-sheet`: stills for the owner's choice of the
// studio's look, under `MERCS_RENDER_OUT`: Instant Action's and the
// multiplayer page at 1920 x 1080, 2560 x 1440 and on the touch frame
// (2400 x 1080), over the title's live backdrop, each drawn three ways (the
// software preview, the studio's `rig` and its `bay`), for three Mechs
// (`MERCS_STUDIO_SHEET_MECHS`, chassis keys; `painted` is the first in a
// design's paint). `MERCS_STUDIO_SHEET_PAGES` (`ia,mp` by default) may name
// the bay's fallbacks instead (`hangar`, `repair`, `mechlab`, `touchbay`),
// drawn over the hall that stands behind them with no room.
//
// `--selftest-preview-studio-bay`: the studio's Mech measured against the
// Mech bay's own close-up of it, pixel for pixel from the room's camera
// (see `selftest_preview_studio_against_bay`).
//
// None writes anything but its log, and its stills under `MERCS_RENDER_OUT`
// where that is set.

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
    // The same frames in parts: the page laid out, the interface repainted
    // where it changed, the room drawn (its films apart), the submission.
    let mut parts: [Vec<f64>; 5] = Default::default();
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
        let laid = started.elapsed().as_secs_f64() * 1000.;
        paint.paint_changed(old.as_ref(), &mut layer);
        let painted = started.elapsed().as_secs_f64() * 1000.;
        old = Some(paint);
        h.begin_frame([0, 0, 0, 255]).unwrap();
        environment.render(&mut h).unwrap();
        let drawn = started.elapsed().as_secs_f64() * 1000.;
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
                let films = environment.film_ms;
                let split = [
                    laid,
                    painted - laid,
                    drawn - painted - films,
                    films,
                    recorded - drawn,
                ];
                for (part, ms) in parts.iter_mut().zip(split) {
                    part.push(ms);
                }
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
    for (name, part) in [
        "the page laid out",
        "the interface repainted",
        "the room recorded",
        "its monitor films",
        "the interface handed over, the submission",
    ]
    .iter()
    .zip(&parts)
    {
        println!(
            "profile: shell frames, CPU, {name}: {}",
            shell_profile_spread(part)
        );
    }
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

/// A founded career with its first Mech chosen, for the bay's pages.
fn studio_career(archive: &Archive, saves: &std::path::Path) -> Shell {
    let mut shell = Shell::new(SaveStore::new(saves.to_path_buf()));
    shell.new_career();
    shell.form.unit_name = "Studio".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(archive);
    shell.finish_cinematic();
    shell
}

/// The first owned Mech worn: half its armour and structure gone from
/// its torsos and arms, its left arm stripped, for Repair's wear.
fn wear_first_mech(shell: &mut Shell) {
    let mech = &mut shell.career.as_mut().expect("a career").hangar[0];
    for piece in [1usize, 2, 3, 5] {
        let p = &mut mech.config.pieces[piece];
        p.armor /= 2;
        p.internal = (p.internal * 2 / 3).max(1);
    }
    mech.config.pieces[4].armor = 0;
    mech.config.pieces[4].internal = 1;
}

/// **One of the bay's pages** brought up for the studio's tests and
/// sheets: `page` is `hangar`, `repair`, `mechlab`, `touch-hangar` or
/// `touch-mechlab`.
fn open_bay_page(shell: &mut Shell, archive: &Archive, page: &str) {
    match page {
        "repair" => {
            shell.select_tab(mercs_shell::Tab::Repair);
        }
        "mechlab" | "touch-mechlab" => {
            shell.select_tab(mercs_shell::Tab::MechLab);
            shell.choose_lab_mech(0);
            shell.select_lab_section(2);
        }
        _ => {
            shell.select_tab(mercs_shell::Tab::Hangar);
            shell.select_mech(0);
        }
    }
    let _ = archive;
}

/// The key of the Mechlab's software picture, where the page made one.
fn lab_picture_key(context: &egui::Context) -> Option<String> {
    context.data(|d| {
        d.get_temp::<(
            String,
            egui::TextureHandle,
            std::sync::Arc<crate::hangar::MechPreviewFrame>,
        )>(egui::Id::new("lab-rendered-image"))
            .map(|(key, _, _)| key)
    })
}

/// The Mechlab's software picture, where the page made one: the
/// desktop's, or the touch lane's.
#[cfg(test)]
fn lab_picture(context: &egui::Context) -> bool {
    lab_picture_key(context).is_some()
        || context.data(|d| {
            d.get_temp::<(
                String,
                egui::TextureHandle,
                std::sync::Arc<crate::hangar::MechPreviewFrame>,
            )>(egui::Id::new("touch-lab-image"))
                .is_some()
        })
}

/// `--selftest-preview-cost`: see the file's head.
pub fn selftest_preview_cost(bytes: Vec<u8>) {
    let (width, height, frames) = shell_profile_size();
    let archive = bind_random_catalog(
        Archive::open(bytes).expect("archive"),
        &std::env::var("MERCS_PRJ").unwrap_or_default(),
    );
    let saves = std::env::temp_dir().join(format!("mercs-preview-cost-{}", std::process::id()));
    // `MERCS_PREVIEW_COST_PAGE`: Instant Action's (`ia`, the default), or
    // one of the bay's fallbacks with no room (`hangar`, `repair`,
    // `mechlab`, the touch Hangar's lane `touchbay`).
    let page = std::env::var("MERCS_PREVIEW_COST_PAGE").unwrap_or_else(|_| "ia".to_owned());
    let mut shell = if page == "ia" {
        let mut shell = Shell::new(SaveStore::new(saves.clone()));
        shell.open_instant_action_setup(&archive, 32202);
        assert!(shell.instant_action_open(), "Instant Action did not open");
        shell
    } else {
        let mut shell = studio_career(&archive, &saves);
        if page == "repair" {
            wear_first_mech(&mut shell);
        }
        open_bay_page(&mut shell, &archive, &page);
        shell
    };
    let mut host = ui::UiHost::new();
    if page == "touchbay" {
        host.set_touch(true);
        host.fit_touch_frame();
    } else {
        host.set_reference_height(1080.);
    }
    // The Mechlab's Mech turns only by a drag: turned here as a slow drag
    // would, 0.02 radians a frame.
    let lab = page == "mechlab";
    let mut lab_turn = std::f32::consts::PI + 0.2;
    let mut lab_key = None;
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
    let mut studio = crate::preview_studio::Studio::default();
    let studio_on = studio.available();
    println!(
        "selftest: preview cost {width}x{height}, the page {page}, its preview turning ({}), {}",
        if crate::remake::enabled() {
            "remade where a package is"
        } else {
            "the archive's"
        },
        if studio_on {
            "drawn by the preview studio (the default; MERCS_PREVIEW_STUDIO=off for the software preview)"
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
        if lab {
            lab_turn += 0.02;
            host.context()
                .data_mut(|d| d.insert_temp(egui::Id::new("lab-turn"), lab_turn));
        }
        let started = std::time::Instant::now();
        let (paint, run) = host.run((width, height), |ctx| {
            crate::preview_studio::set_active(ctx, studio_on);
            screens::draw(ctx, &mut shell, &archive, &mut notice, &mut effect);
        });
        studio.after_ui(host.context());
        // The Mechlab's software picture is its own, kept by its key.
        let lab_picture_new = lab && {
            let key = lab_picture_key(host.context());
            let new = key.is_some() && key != lab_key;
            lab_key = key;
            new
        };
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
        let new_picture = screens::bay_detail::pictures_shown() > pictures || lab_picture_new;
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
                ", its picture {:?}, its device memory {:.1} MB",
                studio.picture(),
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

/// The ways a sheet draws each page (`MERCS_STUDIO_SHEET_WAYS`): the
/// software preview, the studio's `rig` and `bay`, and `shadowed` (the bay
/// under its sun as the room shadows it) where asked.
fn sheet_ways() -> Vec<&'static str> {
    let asked =
        std::env::var("MERCS_STUDIO_SHEET_WAYS").unwrap_or_else(|_| "software,rig,bay".to_owned());
    ["software", "rig", "bay", "shadowed"]
        .into_iter()
        .filter(|way| asked.split(',').any(|a| a.trim() == *way))
        .collect()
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
    // `MERCS_STUDIO_SHEET_PAGES`: Instant Action's and the multiplayer page
    // (`ia,mp`, the default), and the bay's fallbacks with no room
    // (`hangar`, `repair`, `mechlab`, `touchbay`).
    let pages = std::env::var("MERCS_STUDIO_SHEET_PAGES").unwrap_or_else(|_| "ia,mp".to_owned());
    let pages: Vec<&str> = pages.split(',').map(str::trim).collect();
    let lanes_pages = pages.iter().any(|p| *p == "ia" || *p == "mp");
    for (frame, (width, height)) in [
        ("1920x1080", (1920u32, 1080u32)),
        ("2560x1440", (2560, 1440)),
        ("touch", (2400, 1080)),
    ] {
        if !lanes_pages {
            continue;
        }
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
        for page in ["ia", "mp"].into_iter().filter(|p| pages.contains(p)) {
            for &mech in &mechs {
                let chassis = if mech == "painted" { first } else { mech };
                for way in sheet_ways() {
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
                    studio.set_look(if way == "rig" {
                        crate::preview_studio::Look::Rig
                    } else {
                        crate::preview_studio::Look::Bay
                    });
                    studio.set_sun(if way == "shadowed" {
                        crate::preview_studio::Sun::Shadowed
                    } else {
                        crate::preview_studio::Sun::Open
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
    preview_studio_bay_sheet(&bytes, &archive, &out, &pages, turn);
    println!("selftest: ok");
}

/// **The bay's fallbacks for the sheet** (`--selftest-preview-studio-sheet`
/// with `MERCS_STUDIO_SHEET_PAGES` naming them): the desktop Hangar
/// (`hangar`: an owned Mech and two on the market), Repair (`repair`: the
/// owned Mech worn) and the Mechlab (`mechlab`: the owned Mech, its third
/// section chosen) at 1920 x 1080 and 2560 x 1440, and the touch Hangar's
/// lane (`touchbay`) on the touch frame; with no room, over the hall the
/// client stands behind them then, each drawn three ways.
fn preview_studio_bay_sheet(
    bytes: &[u8],
    archive: &Archive,
    out: &std::path::Path,
    pages: &[&str],
    turn: f64,
) {
    let saves = std::env::temp_dir().join(format!("mercs-studio-bay-sheet-{}", std::process::id()));
    for (frame, (width, height)) in [
        ("1920x1080", (1920u32, 1080u32)),
        ("2560x1440", (2560, 1440)),
        ("touch", (2400, 1080)),
    ] {
        let touch = frame == "touch";
        let wanted: Vec<&str> = pages
            .iter()
            .copied()
            .filter(|p| ["hangar", "repair", "mechlab", "touchbay"].contains(p))
            .filter(|p| (*p == "touchbay") == touch)
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
        // The hall of the career's Mechs, as the client builds it.
        let chassis: Vec<String> = studio_career(archive, &saves)
            .career
            .as_ref()
            .map(|c| {
                c.hangar
                    .iter()
                    .map(|m| chassis_of(archive.bytes(), &m.chassis_key, &m.designation))
                    .collect()
            })
            .unwrap_or_default();
        let _ = std::fs::remove_dir_all(&saves);
        let hall =
            crate::hangar::build(bytes, &chassis).unwrap_or_else(crate::hangar::Hangar::empty);
        h.upload_images(&hall.images);
        for page in wanted {
            // On the market: its first Mech (the archive's everywhere,
            // having no package) and its second (remade by the software
            // preview too).
            let mechs: &[&str] = match page {
                "repair" => &["worn"],
                "mechlab" => &["owned"],
                _ => &["owned", "market", "remade"],
            };
            for &mech in mechs {
                for way in sheet_ways() {
                    let mut shell = studio_career(archive, &saves);
                    if mech == "worn" {
                        wear_first_mech(&mut shell);
                    }
                    open_bay_page(&mut shell, archive, page);
                    if mech == "market" {
                        shell.select_for_sale(0);
                    } else if mech == "remade" {
                        shell.select_for_sale(1);
                    }
                    let mut host = ui::UiHost::new();
                    if touch {
                        host.set_touch(true);
                        host.fit_touch_frame();
                    } else {
                        host.set_reference_height(1080.);
                    }
                    let mut environment = crate::shell_environment::Environment::default();
                    let mut studio = crate::preview_studio::Studio::default();
                    let on = way != "software";
                    studio.set_look(if way == "rig" {
                        crate::preview_studio::Look::Rig
                    } else {
                        crate::preview_studio::Look::Bay
                    });
                    studio.set_sun(if way == "shadowed" {
                        crate::preview_studio::Sun::Shadowed
                    } else {
                        crate::preview_studio::Sun::Open
                    });
                    let mut layer = Framebuffer::new(width, height);
                    let mut underlay = Framebuffer::new(1, 1);
                    let mut old: Option<ui::UiPaint> = None;
                    let started = std::time::Instant::now();
                    let mut last = None;
                    // As Instant Action's sheet: four seconds, and the
                    // software's pictures settled where it draws.
                    loop {
                        let pictures = screens::bay_detail::pictures_shown();
                        screens::bay_detail::hold_preview_turn(host.context(), turn);
                        host.context().data_mut(|d| {
                            d.insert_temp(egui::Id::new("lab-turn"), turn as f32);
                        });
                        let (paint, _) = host.run((width, height), |ctx| {
                            // No room: the shell's glass panels, as the
                            // client lays them over the hall.
                            environment.begin_ui(ctx, false);
                            crate::preview_studio::set_active(ctx, on);
                            screens::draw(ctx, &mut shell, archive, &mut None, &mut None);
                        });
                        studio.after_ui(host.context());
                        paint.paint_changed(old.as_ref(), &mut layer);
                        paint.paint_underlay(old.as_ref(), &mut underlay);
                        old = Some(paint);
                        if screens::bay_detail::pictures_shown() > pictures {
                            last = Some(std::time::Instant::now());
                        }
                        let settled = last.is_none_or(|l| l.elapsed().as_secs_f64() > 0.5);
                        if (started.elapsed().as_secs_f64() > 4. && settled)
                            || started.elapsed().as_secs() > 30
                        {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(16));
                    }
                    h.begin_frame(palette::FIELD_BLACK.array()).unwrap();
                    crate::hangar::draw(&hall, &mut h, (width, height), 0.0);
                    h.frame_boundary();
                    let lane = old.as_ref().and_then(ui::UiPaint::studio_lane);
                    if let Some(lane) = lane {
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
                    let request = studio.request();
                    println!(
                        "selftest: wrote {name} ({}, selected {:?}, wear {:?}, remade {}, lane {lane:?})",
                        if on {
                            format!("studio drew {}", studio.drawn)
                        } else {
                            "software".to_owned()
                        },
                        request.and_then(|r| r.selected),
                        request.map(|r| r.wear),
                        request.is_some_and(|r| r.model.remade().is_some()),
                    );
                    let _ = std::fs::remove_dir_all(&saves);
                }
            }
        }
    }
}

/// One picture's mean colour over a set of its pixels: `[r, g, b]` levels.
fn studio_bay_mean(frame: &[[u8; 4]], pixels: &[usize]) -> [f64; 3] {
    let mut sum = [0f64; 3];
    for &i in pixels {
        for c in 0..3 {
            sum[c] += f64::from(frame[i][c]);
        }
    }
    sum.map(|v| v / pixels.len().max(1) as f64)
}

/// `--selftest-preview-studio-bay`: **the studio's Mech against the Mech
/// bay's own close-up of it** (ADR 0310). The bay's Hangar close-up is drawn
/// by its room, each Mech of `MERCS_STUDIO_SHEET_MECHS` (`timbrwlf,atlas,
/// commando`) held at `MERCS_STUDIO_SHEET_TURN` (pi + 0.75); then the same
/// Mech in the preview studio from the room's own camera and pose, so the
/// two pictures meet pixel for pixel: the studio's `bay` look with its sun
/// open (as built), shadowed by the room's casters, off (the control that
/// tells the faces the sun lights), and the `rig` look. On the pixels both
/// pictures hold the Mech (each one's picking target), it prints each
/// picture's mean colour over the faces the sun lights (where the open sun
/// adds more than 6 levels over none) and over the rest, each section's
/// pixels in the room's target and the studio's against the Mech's own
/// tagging (`shell_model::section_census`), and the room's camera's pitch
/// against the studio's own framing's. Stills under `MERCS_RENDER_OUT`:
/// `bay-<mech>-room.png`, `bay-<mech>-studio-<open|shadowed|nosun|rig>.png`
/// and `bay-<mech>-mask.png`.
pub fn selftest_preview_studio_against_bay(bytes: Vec<u8>) {
    use crate::hardware::shell_world::scene::{Package, Scene};
    use crate::preview_studio::{Look, Request, Studio, Sun, Turn, View};
    let Some(out) = std::env::var_os("MERCS_RENDER_OUT").map(PathBuf::from) else {
        println!("selftest: set MERCS_RENDER_OUT to a folder for the stills");
        return;
    };
    let _ = std::fs::create_dir_all(&out);
    let archive = Archive::open(bytes).expect("archive");
    let (width, height, _) = shell_profile_size();
    let mechs = std::env::var("MERCS_STUDIO_SHEET_MECHS")
        .unwrap_or_else(|_| "timbrwlf,atlas,commando".to_owned());
    let turn = std::env::var("MERCS_STUDIO_SHEET_TURN")
        .ok()
        .and_then(|t| t.parse::<f64>().ok())
        .unwrap_or(std::f64::consts::PI + 0.75);
    let saves = std::env::temp_dir().join(format!("mercs-studio-bay-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(saves.clone()));
    prepare_store_review(&mut shell, &archive);
    shell.screen = mercs_shell::Screen::Hangar;
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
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
    let mut layer = Framebuffer::new(width, height);
    let save = |name: &str, frame: &Framebuffer| {
        std::fs::write(
            out.join(name),
            mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
        )
        .unwrap();
    };
    for chassis in mechs.split(',').map(str::trim) {
        let Some(mech) = crate::hangar::MechPreview::build(archive.bytes(), chassis) else {
            println!("selftest: no chassis {chassis}");
            continue;
        };
        let mech = Arc::new(mech);
        // **The room's close-up**, the turn held, until the view settles
        // and the temporal anti-aliasing has had its frames.
        let mut old = None;
        let settle = std::time::Instant::now();
        let mut frame = 0usize;
        let room = loop {
            screens::bay_detail::hold_preview_turn(host.context(), turn);
            let (paint, _) = host.run((width, height), |ctx| {
                environment.begin_ui(ctx, true);
                screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                let key = egui::Id::new("shell-world-request");
                ctx.data_mut(|d| {
                    if let Some(mut request) = d.get_temp::<crate::shell_environment::Request>(key)
                    {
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
            frame += 1;
            if frame >= 60 && settle.elapsed().as_secs_f64() > 3. && environment.review_stable() {
                // The room's picture alone, no interface over it.
                break h.read_back().unwrap();
            }
            assert!(frame < 3000, "the view never settled");
            h.frame_boundary();
            h.screen(&layer, ui::next_revision());
            h.present().unwrap();
            h.wait().unwrap();
        };
        let scene = environment.scene.as_ref().unwrap();
        assert!(scene.last_error.is_none(), "{:?}", scene.last_error);
        let room_ids = scene.world.read_ids(&h).unwrap();
        let close = environment.drawn_close.expect("the room drew a close-up");
        let request = environment.request.clone().expect("a Mech on the stand");
        save(&format!("bay-{chassis}-room.png"), &room);
        // **The same Mech in the studio**, from the room's camera and pose.
        let view = View {
            view_projection: close.view_projection,
            eye: close.eye,
            pose: close.mech_pose,
        };
        let screen = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width as f32, height as f32) / request.scale,
        );
        let mut pictures = Vec::new();
        for (name, look, sun) in [
            ("open", Look::Bay, Sun::Open),
            ("shadowed", Look::Bay, Sun::Shadowed),
            ("nosun", Look::Bay, Sun::Off),
            ("rig", Look::Rig, Sun::Open),
        ] {
            let mut studio = Studio::default();
            studio.set_look(look);
            studio.set_sun(sun);
            studio.set_view(Some(view));
            let now = host.context().input(|i| i.time);
            studio.set_request(Some(Request {
                model: mech.clone(),
                wear: request.wear,
                rect: screen,
                scale: request.scale,
                turn: Turn {
                    angle: turn,
                    speed: 0.,
                    paused: true,
                    hold_until: now,
                    time: now,
                    at: std::time::Instant::now(),
                },
                selected: None,
                click: None,
            }));
            h.begin_frame([0, 0, 0, 255]).unwrap();
            h.frame_boundary();
            assert!(
                studio.draw(
                    &mut h,
                    [0, 0, width, height],
                    &Framebuffer::new(1, 1),
                    ui::next_revision()
                ),
                "the studio would not draw: {:?}",
                studio.failed()
            );
            h.present().unwrap();
            h.wait().unwrap();
            let still = h.read_back().unwrap();
            let ids = studio.read_ids(&h).expect("the studio's picking target");
            save(&format!("bay-{chassis}-studio-{name}.png"), &still);
            println!(
                "selftest: bay against studio, {chassis}: the studio {name}, its device memory {:.1} MB",
                studio.device_bytes() as f64 / 1e6
            );
            pictures.push((name, still, ids));
        }
        // The pixels both pictures hold the Mech on, and the faces the sun
        // lights there (the open sun over none).
        let studio_ids = &pictures[0].2;
        let n = (width * height) as usize;
        let in_room = (0..n).filter(|&i| room_ids[i] < 8).count();
        let in_studio = (0..n).filter(|&i| studio_ids[i] < 8).count();
        let both: Vec<usize> = (0..n)
            .filter(|&i| room_ids[i] < 8 && studio_ids[i] < 8)
            .collect();
        let level = |p: [u8; 4]| i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2]);
        let (open, none) = (&pictures[0].1.colour, &pictures[2].1.colour);
        let (lit, shaded): (Vec<usize>, Vec<usize>) = both
            .iter()
            .partition(|&&i| level(open[i]) - level(none[i]) > 6);
        let mut mask = Framebuffer::new(width, height);
        for &i in &lit {
            mask.colour[i] = [255, 255, 255, 255];
        }
        for &i in &shaded {
            mask.colour[i] = [96, 96, 96, 255];
        }
        save(&format!("bay-{chassis}-mask.png"), &mask);
        println!(
            "selftest: bay against studio, {chassis} ({}): Mech pixels room {in_room}, studio {in_studio}, both {} (overlap {:.3}); faces the sun lights {}, the rest {}; stand {}",
            if mech.remade().is_some() {
                "remade"
            } else {
                "the archive's"
            },
            both.len(),
            both.len() as f64 / (in_room + in_studio - both.len()).max(1) as f64,
            lit.len(),
            shaded.len(),
            close.stand
        );
        let line = |name: &str, frame: &[[u8; 4]]| {
            let (l, s, a) = (
                studio_bay_mean(frame, &lit),
                studio_bay_mean(frame, &shaded),
                studio_bay_mean(frame, &both),
            );
            println!(
                "selftest: bay against studio, {chassis}: {name:>9} lit [{:.1} {:.1} {:.1}] shaded [{:.1} {:.1} {:.1}] all [{:.1} {:.1} {:.1}]",
                l[0], l[1], l[2], s[0], s[1], s[2], a[0], a[1], a[2]
            );
        };
        line("room", &room.colour);
        for (name, still, _) in &pictures {
            line(name, &still.colour);
        }
        // Each section's pixels in the two targets, and the Mech's tagging.
        let count = |ids: &[u32]| {
            let mut c = [0usize; 8];
            for &id in ids {
                if id < 8 {
                    c[id as usize] += 1;
                }
            }
            c
        };
        println!(
            "selftest: bay against studio, {chassis}: section pixels room {:?}, studio {:?}; triangles by section (8 untagged) {:?}",
            count(&room_ids),
            count(studio_ids),
            crate::shell_model::section_census(&mech)
        );
        // The room's camera's pitch, and the studio's own framing's (the
        // software preview's: the eye 0.08 heights above the middle, 2.4
        // heights back, or 3.6 radii for a wide remade Mech).
        let (e, t) = (close.eye, close.target);
        let across = ((e[0] - t[0]).powi(2) + (e[1] - t[1]).powi(2)).sqrt();
        println!(
            "selftest: bay against studio, {chassis}: the room's camera looks down {:.2} degrees from {:.2} m; the studio's framing {:.2} degrees (at 2.4 heights back)",
            (e[2] - t[2]).atan2(across).to_degrees(),
            (0..3).map(|i| (e[i] - t[i]).powi(2)).sum::<f32>().sqrt(),
            (0.08f32).atan2(2.4).to_degrees()
        );
    }
    let _ = std::fs::remove_dir_all(&saves);
    println!("selftest: ok");
}

/// **Instant Action's page drawn into `h`'s frame as the shell draws it**
/// (tests: the headset panel's source, `vr_frames`): the page's Mech held at
/// a turn and handed to the preview studio, which draws it under the
/// interface where `draw_studio`; else the lane is left as the interface
/// leaves it for the studio (the control). Answers the lane.
#[cfg(test)]
pub(crate) fn studio_instant_action_frame(
    h: &mut hardware::Hardware,
    size: (u32, u32),
    draw_studio: bool,
) -> [u32; 4] {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let archive = bind_random_catalog(
        Archive::open(std::fs::read(&path).expect("MW2.PRJ")).expect("archive"),
        &path,
    );
    let saves = std::env::temp_dir().join(format!("mercs-studio-vr-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(saves.clone()));
    shell.open_instant_action_setup(&archive, 32202);
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let mut studio = crate::preview_studio::Studio::default();
    let mut layer = Framebuffer::new(size.0, size.1);
    let mut underlay = Framebuffer::new(1, 1);
    let mut old: Option<ui::UiPaint> = None;
    // Its words written in: four seconds of passes.
    let started = std::time::Instant::now();
    while started.elapsed().as_secs_f64() < 4. {
        screens::bay_detail::hold_preview_turn(host.context(), std::f64::consts::PI + 0.75);
        let (paint, _) = host.run(size, |ctx| {
            crate::preview_studio::set_active(ctx, true);
            screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
        });
        studio.after_ui(host.context());
        paint.paint_changed(old.as_ref(), &mut layer);
        paint.paint_underlay(old.as_ref(), &mut underlay);
        old = Some(paint);
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let lane = old
        .as_ref()
        .and_then(ui::UiPaint::studio_lane)
        .expect("Instant Action marked its lane");
    h.resize_frame(size.0, size.1);
    h.begin_frame([0, 0, 0, 255]).unwrap();
    h.frame_boundary();
    if draw_studio {
        assert!(
            studio.draw(h, lane, &underlay, ui::next_revision()),
            "the studio would not draw: {:?}",
            studio.failed()
        );
    }
    h.screen(&layer, ui::next_revision());
    h.present().unwrap();
    let _ = std::fs::remove_dir_all(&saves);
    lane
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

    /// **The bay's fallbacks hand their Mech to the studio where no room
    /// stands** (ADR 0310): the desktop Hangar, Repair (the Hangar's own
    /// preview, its Mech worn), the Mechlab and the touch Mechlab's lane
    /// (each its chosen section handed over, its Mech still) and the touch
    /// Hangar's lane each submit their Mech and mark their lane, and make
    /// no software picture. Where a room stands, the
    /// room draws the Mech as before: the page hands it to the room, and
    /// nothing to the studio, lever or no. With the studio not standing the
    /// pages draw their software preview as before: the control.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_bays_fallbacks_hand_their_mech_to_the_studio_where_no_room_stands() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let archive = bind_random_catalog(
            Archive::open(std::fs::read(&path).expect("MW2.PRJ")).expect("archive"),
            &path,
        );
        let room_request = egui::Id::new("shell-world-request");
        for page in [
            "hangar",
            "repair",
            "mechlab",
            "touch-hangar",
            "touch-mechlab",
        ] {
            let saves = std::env::temp_dir()
                .join(format!("mercs-studio-bay-{page}-{}", std::process::id()));
            let mut shell = studio_career(&archive, &saves);
            if page == "repair" {
                wear_first_mech(&mut shell);
            }
            open_bay_page(&mut shell, &archive, page);
            for (studio, room) in [(true, false), (true, true), (false, false)] {
                let mut host = ui::UiHost::new();
                let touch = page.starts_with("touch-");
                let size = if touch {
                    host.set_touch(true);
                    host.fit_touch_frame();
                    (2400, 1080)
                } else {
                    host.set_reference_height(1080.);
                    (1920, 1080)
                };
                let pictures = screens::bay_detail::pictures_shown();
                let mut last = None;
                // Four passes; the control's until its picture is in (the
                // touch lane's is made off the frame), ten seconds at most.
                let started = std::time::Instant::now();
                for index in 0.. {
                    let made = screens::bay_detail::pictures_shown() > pictures
                        || lab_picture(host.context());
                    if index >= 4 && (studio || made || started.elapsed().as_secs() > 10) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    let (paint, _) = host.run(size, |ctx| {
                        // As the room's `begin_ui` says it stands.
                        ctx.data_mut(|d| {
                            d.insert_temp(egui::Id::new("shell-world-active"), room);
                            d.remove::<crate::shell_environment::Request>(room_request);
                        });
                        crate::preview_studio::set_active(ctx, studio);
                        screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                    });
                    let context = host.context();
                    let roomed = context.data(|d| {
                        d.get_temp::<crate::shell_environment::Request>(room_request)
                            .is_some()
                    });
                    last = Some((paint, crate::preview_studio::take(context), roomed));
                }
                let (paint, request, roomed) = last.expect("a pass");
                let made =
                    screens::bay_detail::pictures_shown() > pictures || lab_picture(host.context());
                let case = format!("{page}, studio {studio}, room {room}");
                match (studio, room) {
                    (true, false) => {
                        let request = request
                            .unwrap_or_else(|| panic!("{case}: no Mech handed to the studio"));
                        let lane = paint
                            .studio_lane()
                            .unwrap_or_else(|| panic!("{case}: no lane marked"));
                        assert!(lane[2] > 100 && lane[3] > 100, "{case}: lane {lane:?}");
                        // One preview on the page: one lane, one studio.
                        assert_eq!(paint.studio_marks(), 1, "{case}: lanes marked");
                        assert!(!made, "{case}: a software picture was made");
                        assert!(!roomed, "{case}: the Mech was handed to a room");
                        let lab = page.ends_with("mechlab");
                        assert_eq!(
                            request.selected,
                            lab.then_some(2),
                            "{case}: the section handed over"
                        );
                        if page == "repair" {
                            assert!(
                                request.wear.iter().any(|w| *w > 0),
                                "{case}: the worn Mech handed over unworn"
                            );
                        }
                        if lab {
                            assert!(request.turn.paused, "{case}: the lab's Mech turns");
                        }
                    }
                    (true, true) => {
                        assert!(request.is_none(), "{case}: the studio was handed a Mech");
                        assert!(paint.studio_lane().is_none(), "{case}: a lane marked");
                        assert!(roomed, "{case}: the room was handed no Mech");
                        assert!(!made, "{case}: a software picture was made");
                    }
                    _ => {
                        assert!(request.is_none() && paint.studio_lane().is_none());
                        assert!(!roomed, "{case}: the Mech was handed to a room");
                        assert!(made, "{case}: no software picture: the control");
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&saves);
        }
    }

    /// **A click on the Mechlab's Mech in the studio names the section the
    /// picture shows** (ADR 0310), as a click on the room's does: the page
    /// hands the click to the studio, which reads the section under it from
    /// its own picking target after it draws; the host hands that to the
    /// shell, and the page's next Mech carries it as its chosen section,
    /// marked. A click off the Mech chooses nothing.
    #[test]
    #[ignore = "needs an original MW2.PRJ (MERCS_PRJ) and a working GPU adapter"]
    fn gpu_a_click_on_the_mechlabs_mech_in_the_studio_names_its_section() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let archive = bind_random_catalog(
            Archive::open(std::fs::read(&path).expect("MW2.PRJ")).expect("archive"),
            &path,
        );
        let saves = std::env::temp_dir().join(format!("mercs-studio-pick-{}", std::process::id()));
        let mut shell = studio_career(&archive, &saves);
        open_bay_page(&mut shell, &archive, "mechlab");
        let size = (1920u32, 1080u32);
        let mut h = hardware::Hardware::headless(size.0, size.1).expect("GPU adapter");
        let mut host = ui::UiHost::new();
        host.set_reference_height(1080.);
        let mut studio = crate::preview_studio::Studio::default();
        let mut underlay = Framebuffer::new(1, 1);
        let mut old: Option<ui::UiPaint> = None;
        let mut frame = |host: &mut ui::UiHost,
                         shell: &mut Shell,
                         studio: &mut crate::preview_studio::Studio| {
            let (paint, _) = host.run(size, |ctx| {
                crate::preview_studio::set_active(ctx, true);
                screens::draw(ctx, shell, &archive, &mut None, &mut None);
            });
            studio.after_ui(host.context());
            let selected = studio.request().and_then(|r| r.selected);
            paint.paint_underlay(old.as_ref(), &mut underlay);
            let lane = paint.studio_lane();
            old = Some(paint);
            h.begin_frame([0, 0, 0, 255]).unwrap();
            h.frame_boundary();
            if let Some(lane) = lane {
                assert!(
                    studio.draw(&mut h, lane, &underlay, ui::next_revision()),
                    "the studio would not draw: {:?}",
                    studio.failed()
                );
            }
            h.present().unwrap();
            h.wait().unwrap();
            if let Some(section) = studio.take_picked() {
                shell.select_lab_section(usize::from(section));
            }
            (lane, selected, studio.read_ids(&h))
        };
        let (mut lane, mut ids) = (None, None);
        for _ in 0..4 {
            let (l, selected, i) = frame(&mut host, &mut shell, &mut studio);
            assert_eq!(selected, Some(2), "the chosen section handed over");
            (lane, ids) = (l, i);
        }
        let lane = lane.expect("the Mechlab marked its lane");
        let ids = ids.expect("the studio's picking target");
        assert_eq!(ids.len(), (lane[2] * lane[3]) as usize);
        // The section most seen in the picture that is not the chosen one,
        // and a pixel of it near its middle; and a pixel off the Mech.
        let mut counts = [0usize; 8];
        for id in &ids {
            if *id < 8 {
                counts[*id as usize] += 1;
            }
        }
        println!("selftest: the studio's section pixels {counts:?}");
        let wanted = (0..8)
            .filter(|s| *s != 2)
            .max_by_key(|s| counts[*s])
            .expect("a section");
        assert!(
            counts[wanted] > 200,
            "too few pixels of {wanted}: {counts:?}"
        );
        let at = |id: usize| -> (u32, u32) {
            let pixels: Vec<usize> = (0..ids.len()).filter(|i| ids[*i] as usize == id).collect();
            let i = pixels[pixels.len() / 2];
            ((i % lane[2] as usize) as u32, (i / lane[2] as usize) as u32)
        };
        let on = at(wanted);
        // Between the section cards, which stand 200 wide over the lane's
        // two sides, each a button as a whole.
        let off = (0..ids.len())
            .map(|i| ((i % lane[2] as usize) as u32, (i / lane[2] as usize) as u32))
            .find(|(x, y)| {
                ids[(y * lane[2] + x) as usize] >= 8
                    && (220..lane[2] - 220).contains(x)
                    && (40..lane[3] - 40).contains(y)
            })
            .expect("a pixel off the Mech");
        let scale = host.context().pixels_per_point();
        let click = |host: &mut ui::UiHost, pixel: (u32, u32)| {
            let pos = egui::pos2(
                (lane[0] + pixel.0) as f32 / scale + 0.25,
                (lane[1] + pixel.1) as f32 / scale + 0.25,
            );
            host.push_event(egui::Event::PointerMoved(pos));
            pos
        };
        let press = |host: &mut ui::UiHost, pos: egui::Pos2, pressed: bool| {
            host.push_event(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        };
        // Off the Mech first: nothing is chosen.
        let pos = click(&mut host, off);
        frame(&mut host, &mut shell, &mut studio);
        press(&mut host, pos, true);
        frame(&mut host, &mut shell, &mut studio);
        press(&mut host, pos, false);
        for _ in 0..6 {
            frame(&mut host, &mut shell, &mut studio);
        }
        assert_eq!(
            shell.mechlab_view(&archive).selected_section,
            2,
            "a click off the Mech chose a section"
        );
        let pos = click(&mut host, on);
        frame(&mut host, &mut shell, &mut studio);
        press(&mut host, pos, true);
        frame(&mut host, &mut shell, &mut studio);
        press(&mut host, pos, false);
        let mut handed = None;
        for _ in 0..8 {
            let (_, selected, _) = frame(&mut host, &mut shell, &mut studio);
            handed = selected;
        }
        assert_eq!(
            shell.mechlab_view(&archive).selected_section,
            wanted,
            "the click at {on:?} of the lane named another section"
        );
        assert_eq!(
            handed,
            u8::try_from(wanted).ok(),
            "the page's Mech does not carry the section chosen"
        );
        let _ = std::fs::remove_dir_all(&saves);
    }
    /// **A lost device brings the studio back with its Mech on the next**
    /// (ADR 0310), as far as a test can lose one (`Hardware::lose_for_test`,
    /// the shell's own `MERCS_SHELL_LOSE_DEVICE`): Instant Action's Mech
    /// drawn on a device; that device lost; a draw on it, with the studio's
    /// state held and again after it was let go, is the loss and stands
    /// nothing down; the state let go as the shell's recovery lets it go;
    /// and on a new device the same Mech at the same turn is drawn again, to
    /// within a few pixels of the first. With no device the studio does not
    /// stand, and the page draws its software preview (the page's control,
    /// `instant_action_hands_its_mech_to_the_studio`).
    #[test]
    #[ignore = "needs an original MW2.PRJ (MERCS_PRJ) and a working GPU adapter"]
    fn gpu_a_lost_device_brings_the_studio_back_with_its_mech() {
        // A device's wait has no limit: abort rather than hold the GPU.
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                wait.recv_timeout(std::time::Duration::from_secs(180))
            {
                eprintln!("the studio's device-loss test: no result in 180 s; aborting");
                std::process::abort();
            }
        });
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let archive = bind_random_catalog(
            Archive::open(std::fs::read(&path).expect("MW2.PRJ")).expect("archive"),
            &path,
        );
        let saves = std::env::temp_dir().join(format!("mercs-studio-loss-{}", std::process::id()));
        let mut shell = Shell::new(SaveStore::new(saves.clone()));
        shell.open_instant_action_setup(&archive, 32202);
        let size = (1280u32, 720u32);
        let mut host = ui::UiHost::new();
        host.set_reference_height(1080.);
        let mut studio = crate::preview_studio::Studio::default();
        let mut underlay = Framebuffer::new(1, 1);
        let mut old: Option<ui::UiPaint> = None;
        let started = std::time::Instant::now();
        while started.elapsed().as_secs_f64() < 3. {
            screens::bay_detail::hold_preview_turn(host.context(), std::f64::consts::PI + 0.75);
            let (paint, _) = host.run(size, |ctx| {
                crate::preview_studio::set_active(ctx, true);
                screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
            });
            studio.after_ui(host.context());
            paint.paint_underlay(old.as_ref(), &mut underlay);
            old = Some(paint);
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        let lane = old
            .as_ref()
            .and_then(ui::UiPaint::studio_lane)
            .expect("Instant Action marked its lane");
        let draw = |h: &mut hardware::Hardware, studio: &mut crate::preview_studio::Studio| {
            h.begin_frame([0, 0, 0, 255]).unwrap();
            h.frame_boundary();
            let drew = studio.draw(h, lane, &underlay, 7);
            h.present().unwrap();
            h.wait().unwrap();
            (drew, h.read_back().unwrap().colour)
        };
        // Pixels of the lane the Mech (or the underlay) lit.
        let shown = |frame: &[[u8; 4]]| {
            (lane[1]..lane[1] + lane[3])
                .flat_map(|y| (lane[0]..lane[0] + lane[2]).map(move |x| (y * size.0 + x) as usize))
                .filter(|&i| frame[i][..3].iter().any(|c| *c > 12))
                .count()
        };
        let mut first_device = hardware::Hardware::headless(size.0, size.1).expect("GPU adapter");
        let (drew, first) = draw(&mut first_device, &mut studio);
        assert!(drew, "the studio did not draw: {:?}", studio.failed());
        let before = shown(&first);
        assert!(before > 20_000, "no Mech in the lane: {before}");
        assert!(studio.device_bytes() > 0);
        // **The device lost.**
        first_device.lose_for_test("by the test");
        let _ = first_device.wait();
        assert!(first_device.lost().is_some(), "the device is not lost");
        let mut on_lost = Vec::new();
        if first_device.begin_frame([0, 0, 0, 255]).is_ok() {
            first_device.frame_boundary();
            on_lost.push(studio.draw(&mut first_device, lane, &underlay, 7));
            // Again with its state let go: a new world asked of the lost one.
            studio.reset_device();
            on_lost.push(studio.draw(&mut first_device, lane, &underlay, 7));
        }
        println!(
            "selftest: draws on the lost device {on_lost:?}, the studio {:?}",
            studio.failed()
        );
        assert!(
            studio.failed().is_none(),
            "a draw on the lost device stood the studio down: {:?}",
            studio.failed()
        );
        assert!(crate::preview_studio::stands(true, &studio));
        // **As the shell's recovery**: the studio's state goes with it.
        studio.reset_device();
        assert_eq!(studio.device_bytes(), 0);
        drop(first_device);
        let mut second_device = hardware::Hardware::headless(size.0, size.1).expect("a new device");
        let drawn = studio.drawn;
        let (drew, again) = draw(&mut second_device, &mut studio);
        assert!(
            drew,
            "the studio did not draw on the new device: {:?}",
            studio.failed()
        );
        assert_eq!(studio.drawn, drawn + 1);
        assert!(studio.device_bytes() > 0);
        let after = shown(&again);
        let differing = first
            .iter()
            .zip(&again)
            .filter(|(a, b)| a[..3].iter().zip(&b[..3]).any(|(x, y)| x.abs_diff(*y) > 8))
            .count();
        println!(
            "selftest: the Mech's pixels before the loss {before}, after {after}; {differing} pixels differ by more than 8 levels"
        );
        assert!(
            after.abs_diff(before) * 100 < before,
            "{before} against {after}"
        );
        assert!(
            differing * 200 < (lane[2] * lane[3]) as usize,
            "{differing} pixels moved"
        );
        // No device: the studio does not stand.
        assert!(!crate::preview_studio::stands(false, &studio));
        let _ = std::fs::remove_dir_all(&saves);
        let _ = done.send(());
    }
}
