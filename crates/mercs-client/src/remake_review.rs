// `--selftest-remake-bay`: the Commando in the MechBay and the MechLab, as the
// shell's world draws it, archive or remade by `MERCS_MECHS` (ADR 0043), in
// the selected owned Mech's livery. `MERCS_REMAKE_REVIEW_CHASSIS` stands
// another chassis on the stand (`catapult`).
// Local original-asset evidence, written under `MERCS_REMAKE_REVIEW` (default
// `out/remake-bay`); nothing it writes belongs in the repository.
pub fn selftest_remake_bay(bytes: Vec<u8>) {
    use crate::hardware::shell_world::scene::{Package, Scene};
    let archive = Archive::open(bytes).expect("archive");
    let out = std::env::var_os("MERCS_REMAKE_REVIEW")
        .map_or_else(|| crate::bundled::review_output("remake-bay"), PathBuf::from);
    std::fs::create_dir_all(&out).unwrap();
    let mut shell = Shell::new(SaveStore::new(out.join("isolated-saves")));
    prepare_store_review(&mut shell, &archive);
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let width = std::env::var("MERCS_SHELL_REVIEW_WIDTH")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1920)
        .clamp(640, 3840);
    let height = width * 9 / 16;
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
    let mut environment = crate::shell_environment::Environment::default();
    let mode = if crate::remake::enabled() {
        "remade"
    } else {
        "archive"
    };
    // The career's selected Mech's livery, set through the shell when
    // `MERCS_REMAKE_REVIEW_LIVERY` is `scheme:number` (either may be empty for
    // the default), and worn by the Mech the stand shows in its place.
    let identity = shell
        .career
        .as_ref()
        .and_then(|c| c.hangar.get(shell.selection.mech))
        .and_then(|m| m.identity)
        .expect("the review career owns a Mech");
    if let Ok(spec) = std::env::var("MERCS_REMAKE_REVIEW_LIVERY") {
        let mut fields = spec.split(':');
        let scheme = fields.next().unwrap_or("");
        let number = fields.next().unwrap_or("");
        let visor = fields.next().unwrap_or("");
        shell.set_livery(
            identity,
            mercs_campaign::livery::Livery {
                scheme: (!scheme.is_empty()).then(|| scheme.to_owned()),
                number: number.trim().parse().ok(),
                visor: (!visor.is_empty()).then(|| visor.to_owned()),
            },
        );
        assert!(
            shell.take_notice().is_none(),
            "the review livery was refused"
        );
    }
    let (chosen, (scheme, number)) = shell.livery(identity).expect("an owned Mech");
    let chassis =
        std::env::var("MERCS_REMAKE_REVIEW_CHASSIS").unwrap_or_else(|_| "commando".to_owned());
    let visor = chosen
        .visor
        .unwrap_or_else(|| crate::remake::default_visor_for(&chassis));
    println!("selftest: the {chassis} wears {scheme}, number {number:02}, a {visor} windscreen");
    let mut mech = crate::hangar::MechPreview::build(archive.bytes(), &chassis)
        .unwrap_or_else(|| panic!("no chassis {chassis}"));
    mech.wear(archive.bytes(), &chassis, scheme, number, Some(visor));
    let mech = Arc::new(mech);
    println!(
        "selftest: the {chassis} is drawn from {}",
        if mech.remade().is_some() {
            "its package"
        } else {
            "the archive"
        }
    );
    for screen in [mercs_shell::Screen::Hangar, mercs_shell::Screen::MechLab] {
        if screen == mercs_shell::Screen::MechLab {
            shell.select_tab(mercs_shell::Tab::MechLab);
            shell.choose_lab_mech(shell.selection.mech);
        } else {
            shell.screen = screen;
        }
        environment.reset_device();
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
        let mut old = None;
        for frame in 0..60 {
            let (paint, _) = host.run((width, height), |ctx| {
                environment.begin_ui(ctx, true);
                screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                // The review's Mech on the stand, whatever the career
                // selected: the request is otherwise the screen's own.
                let key = egui::Id::new("shell-world-request");
                ctx.data_mut(|d| {
                    if let Some(mut request) = d.get_temp::<crate::shell_environment::Request>(key)
                    {
                        request.model = mech.clone();
                        // `MERCS_REMAKE_REVIEW_TURN`, in degrees from the
                        // screen's own facing, turns it to show its sides: the
                        // insignia and the number.
                        if let Some(turn) = std::env::var("MERCS_REMAKE_REVIEW_TURN")
                            .ok()
                            .and_then(|t| t.parse::<f32>().ok())
                        {
                            request.turn += turn.to_radians();
                        }
                        d.insert_temp(key, request);
                    }
                });
                environment.end_ui(ctx);
            });
            paint.paint_changed(old.as_ref(), &mut layer);
            old = Some(paint);
            h.begin_frame([0, 0, 0, 255]).unwrap();
            environment.render(&mut h).unwrap();
            if frame == 59 {
                let clean = h.read_back().unwrap();
                let turn = std::env::var("MERCS_REMAKE_REVIEW_TURN").unwrap_or_default();
                let path = out.join(format!("{screen:?}-{mode}{turn}-world.png"));
                std::fs::write(
                    &path,
                    mercs_render::png::encode_rgba(clean.width, clean.height, &clean.colour),
                )
                .unwrap();
                println!("selftest: wrote {}", path.display());
                h.begin_frame([0, 0, 0, 255]).unwrap();
                environment.render(&mut h).unwrap();
            }
            h.frame_boundary();
            h.screen(&layer, ui::next_revision());
            h.present().unwrap();
            h.wait().unwrap();
        }
        let scene = environment.scene.as_ref().unwrap();
        assert!(scene.last_error.is_none(), "{:?}", scene.last_error);
        assert!(environment.request.is_some(), "no Mech on the stand");
        let frame = h.read_back().unwrap();
        let path = out.join(format!("{screen:?}-{mode}.png"));
        std::fs::write(
            &path,
            mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
        )
        .unwrap();
        println!("selftest: wrote {}", path.display());
    }
}
