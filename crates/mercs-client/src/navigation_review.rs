// Native evidence for the owner's doorway/cursor refinement; isolated saves.
pub fn selftest_shell_navigation(bytes: Vec<u8>) {
    use mercs_shell::Tab;
    let archive = Archive::open(bytes).unwrap();
    let out = crate::bundled::review_output("shell-navigation");
    std::fs::create_dir_all(&out).unwrap();
    let width = std::env::var("MERCS_SHELL_REVIEW_WIDTH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1920);
    let height = std::env::var("MERCS_SHELL_REVIEW_HEIGHT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1080);
    let mut shell = Shell::new(SaveStore::new(out.join("isolated-saves")));
    prepare_store_review(&mut shell, &archive);
    shell.select_tab(Tab::Bridge);
    let before = shell.career.clone();
    let mut p = NavigationProbe {
        h: hardware::Hardware::headless(width, height).unwrap(),
        env: Default::default(),
        host: ui::UiHost::new(),
        layer: Framebuffer::new(width, height),
        old: None,
        revision: ui::next_revision(),
        out: out.clone(),
        evidence: vec![],
    };
    p.host.set_reference_height(1080.);
    p.settle(&mut shell, &archive);
    assert_eq!(
        p.env.review_navigation()["door_tracks"],
        serde_json::json!([])
    );
    p.capture("cold-spaceport");
    for (label, cursor) in [
        ("cursor-left", [-1., 0.]),
        ("cursor-right", [1., 0.]),
        ("cursor-up", [0., 1.]),
        ("cursor-centre", [0., 0.]),
    ] {
        let start = Instant::now();
        while start.elapsed().as_secs_f32() < 1.2 {
            p.tick(&mut shell, &archive, cursor);
        }
        p.capture(label);
    }
    for (label, tab, arrival, has_exit) in [
        ("port-office", Tab::Personnel, Some("OFFDOORC.SMK"), true),
        ("office-bay", Tab::Hangar, None, true),
        ("bay-office", Tab::Personnel, Some("OFFDOORD.SMK"), false),
        ("office-port", Tab::MercNet, Some("SDOORAB.SMK"), true),
    ] {
        shell.select_tab(tab);
        let start = Instant::now();
        let mut aimed = false;
        let mut opened = false;
        let mut arrived = false;
        loop {
            p.tick(&mut shell, &archive, [0., 0.]);
            let state = p.env.review_navigation();
            if !aimed
                && state["exit"]["elapsed"].as_f64().is_some_and(|t| t > 0.4)
                && state["exit"]["fired"] == false
            {
                assert_eq!(state["opacity"], 0.);
                p.capture(&format!("{label}-aim"));
                aimed = true;
            }
            if !opened
                && state["exit"]["open_progress"]
                    .as_f64()
                    .is_some_and(|t| t > 0.45 && t < 0.9)
            {
                assert_eq!(state["opacity"], 0.);
                p.capture(&format!("{label}-open"));
                opened = true;
            }
            if !arrived
                && state["arrival"].is_string()
                && state["opacity"].as_f64().is_some_and(|v| v < 0.25)
            {
                assert_eq!(state["arrival"].as_str(), arrival);
                assert_eq!(state["door_tracks"], serde_json::json!([arrival.unwrap()]));
                p.capture(&format!("{label}-arrival"));
                arrived = true;
            }
            if p.env.review_stable() {
                break;
            }
            assert!(start.elapsed().as_secs() < 60, "{label}: {state}");
        }
        assert_eq!(aimed, has_exit);
        assert_eq!(opened, has_exit);
        assert_eq!(arrived, arrival.is_some());
        p.capture(&format!("{label}-settled"));
    }
    // Reverse a partially opened departure, then coalesce two destinations.
    shell.select_tab(Tab::Personnel);
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < 0.9 {
        p.tick(&mut shell, &archive, [0., 0.]);
    }
    shell.select_tab(Tab::MercNet);
    p.settle(&mut shell, &archive);
    assert_eq!(p.env.review_navigation()["scene"], "spaceport");
    p.capture("cancelled-exit");
    shell.select_tab(Tab::Personnel);
    p.tick(&mut shell, &archive, [0., 0.]);
    shell.select_tab(Tab::Hangar);
    p.settle(&mut shell, &archive);
    assert_eq!(p.env.review_navigation()["scene"], "mechbay");
    p.capture("latest-destination");
    // The lab opens on its owned list at the bay overview, and only choosing
    // a Mech eases the camera down to it; the hangar's button skips the list.
    shell.select_tab(Tab::MechLab);
    p.settle(&mut shell, &archive);
    assert!(shell.mechlab_view(&archive).choosing);
    // The bay drawn is the exact authored package, not the derived roster layout.
    let bay = &p.env.scene.as_ref().unwrap().manifest;
    assert_eq!(bay.scene, "mechbay");
    assert!(bay.roster_stands.is_empty());
    let authored: serde_json::Value = serde_json::from_slice(
        &std::fs::read(crate::bundled::SHELL_ROOMS.root().join("mechbay/runtime/scene.json")).unwrap(),
    )
    .unwrap();
    let meshes: Vec<&str> = bay.batches.iter().map(|b| b.mesh.as_str()).collect();
    let authored_meshes: Vec<&str> = authored["batches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["mesh"].as_str().unwrap())
        .collect();
    assert_eq!(meshes, authored_meshes, "the authored MechBay meshes");
    p.capture("lab-choose");
    shell.choose_lab_mech(shell.selection.mech);
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < 0.25 {
        p.tick(&mut shell, &archive, [0., 0.]);
    }
    p.capture("lab-easing");
    p.settle(&mut shell, &archive);
    p.capture("lab-chosen");
    shell.select_tab(Tab::Hangar);
    p.settle(&mut shell, &archive);
    shell.view_in_mechlab(shell.selection.mech);
    assert!(!shell.mechlab_view(&archive).choosing);
    p.settle(&mut shell, &archive);
    p.capture("lab-from-hangar");
    // Same-room desk focuses, and Contracts back at the office reference.
    for (label, tab) in [
        ("desk-store", Tab::Store),
        ("desk-personnel", Tab::Personnel),
        ("desk-contracts", Tab::Contracts),
        ("desk-mercnet", Tab::MercNet),
    ] {
        shell.select_tab(tab);
        p.settle(&mut shell, &archive);
        p.capture(label);
    }
    shell.select_tab(Tab::Bridge);
    p.settle(&mut shell, &archive);
    // Opening MercNet marks its letter read. That is the reader's own state,
    // not a transaction, and it has lived in the career since 22244fd moved
    // the letters there, so it is set aside here rather than compared.
    let mut after = shell.career.clone();
    if let (Some(after), Some(before)) = (&mut after, &before) {
        for (letter, was) in after
            .records
            .dispatches
            .iter_mut()
            .zip(&before.records.dispatches)
        {
            letter.read = was.read;
        }
    }
    assert_eq!(after, before, "presentation must not transact");
    if shell.contract_to_choose() {
        shell.select_offer(0);
    }
    shell.accept_offer(&archive);
    p.settle(&mut shell, &archive);
    assert!(matches!(shell.depart(&archive), Effect::Saved(_)));
    assert_eq!(p.env.media_request(&shell), None);
    let committed = shell.career.clone();
    let start = Instant::now();
    let mut captured = false;
    while p.env.departure_door_active() {
        p.tick(&mut shell, &archive, [0., 0.]);
        if !captured && start.elapsed().as_secs_f64() > 0.9 {
            p.capture("boarding-approach-open");
            captured = true;
        }
        let _ = p.env.media_request(&shell);
        assert!(start.elapsed().as_secs() < 4);
    }
    assert!(captured);
    assert_eq!(p.env.media_request(&shell), Some("MTO".into()));
    assert_eq!(shell.career, committed);
    p.capture("boarding-black-before-mto");
    shell.finish_takeoff();
    std::fs::write(
        out.join(format!("navigation-{width}x{height}.json")),
        serde_json::to_vec_pretty(&p.evidence).unwrap(),
    )
    .unwrap();
}

/// Review-only: a room without menus, from each pose in the
/// JSON list at `MERCS_SHELL_CAMERA_SWEEP` (`[{"name", "eye", "target", "fx"}]`),
/// written to `out/shell-camera-sweep/`. For comparing camera candidates.
pub fn selftest_shell_camera_sweep(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let out = std::env::var_os("MERCS_RENDER_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::bundled::review_output("shell-camera-sweep"));
    std::fs::create_dir_all(&out).unwrap();
    let list: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var("MERCS_SHELL_CAMERA_SWEEP").unwrap()).unwrap(),
    )
    .unwrap();
    let (width, height) = if std::env::var_os("MERCS_SHELL_REVIEW_MOTION").is_some() {
        (1280, 720)
    } else {
        (1920, 1080)
    };
    let mut shell = Shell::new(SaveStore::new(out.join("isolated-saves")));
    prepare_store_review(&mut shell, &archive);
    shell.screen = match std::env::var("MERCS_SWEEP_ROOM").as_deref() {
        Ok("office") => mercs_shell::Screen::Personnel,
        Ok("dropship") => mercs_shell::Screen::Briefing,
        Ok("spaceport") => mercs_shell::Screen::Bridge,
        _ => mercs_shell::Screen::MechLab,
    };
    let mut p = NavigationProbe {
        h: hardware::Hardware::headless(width, height).unwrap(),
        env: Default::default(),
        host: ui::UiHost::new(),
        layer: Framebuffer::new(width, height),
        old: None,
        revision: ui::next_revision(),
        out: out.clone(),
        evidence: vec![],
    };
    p.settle(&mut shell, &archive);
    let three = |v: &serde_json::Value| -> [f32; 3] {
        std::array::from_fn(|i| v[i].as_f64().unwrap() as f32)
    };
    let clock = Instant::now();
    for entry in list.as_array().unwrap() {
        let start = Instant::now();
        let fx = entry["fx"].as_f64().unwrap_or(1.5) as f32;
        p.env.review_pose(Some(crate::shell_camera::Pose {
            eye: three(&entry["eye"]),
            target: three(&entry["target"]),
            lens: [fx, fx * 16. / 9.],
            shift: [0., 0.],
        }));
        let ready = p.env.prepare(&p.h, shell.screen, shell.deployed());
        p.h.begin_frame([0, 0, 0, 255]).unwrap();
        if ready {
            p.env.render(&mut p.h).unwrap();
        }
        p.h.frame_boundary();
        p.h.present().unwrap();
        p.h.wait().unwrap();
        let name = entry["name"].as_str().unwrap();
        assert!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        println!("sample {name} {:.5}", clock.elapsed().as_secs_f64());
        p.capture(name);
        if std::env::var_os("MERCS_SHELL_REVIEW_MOTION").is_some() {
            std::thread::sleep(
                std::time::Duration::from_millis(50).saturating_sub(start.elapsed()),
            );
        }
    }
}

struct NavigationProbe {
    h: hardware::Hardware,
    env: crate::shell_environment::Environment,
    host: ui::UiHost,
    layer: Framebuffer,
    old: Option<ui::UiPaint>,
    revision: u64,
    out: PathBuf,
    evidence: Vec<serde_json::Value>,
}
impl NavigationProbe {
    fn tick(&mut self, shell: &mut Shell, archive: &Archive, cursor: [f32; 2]) {
        let ready = self.env.prepare(&self.h, shell.screen, shell.deployed());
        let (paint, _) = self.host.run((self.layer.width, self.layer.height), |ctx| {
            self.env.begin_ui(ctx, ready);
            screens::draw(ctx, shell, archive, &mut None, &mut None);
            self.env.end_ui(ctx);
        });
        self.env.review_cursor(cursor);
        if paint.paint_changed(self.old.as_ref(), &mut self.layer) {
            self.revision = ui::next_revision();
        }
        self.old = Some(paint);
        self.h.begin_frame([0, 0, 0, 255]).unwrap();
        if ready {
            self.env.render(&mut self.h).unwrap();
        }
        self.h.frame_boundary();
        self.h.screen(&self.layer, self.revision);
        self.h.present().unwrap();
        if ready {
            self.env.presented();
        }
        self.h.wait().unwrap();
        assert!(self.env.error.is_none(), "{:?}", self.env.error);
    }
    fn settle(&mut self, shell: &mut Shell, archive: &Archive) {
        let start = Instant::now();
        loop {
            self.tick(shell, archive, [0., 0.]);
            if self.env.scene.is_some() && self.env.review_stable() {
                break;
            }
            assert!(start.elapsed().as_secs() < 60);
        }
    }
    fn capture(&mut self, label: &str) {
        let frame = self.h.read_back().unwrap();
        let name = format!("{label}-{}x{}.png", frame.width, frame.height);
        image::save_buffer(
            self.out.join(&name),
            &frame.colour.iter().flatten().copied().collect::<Vec<_>>(),
            frame.width,
            frame.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
        let mut state = self.env.review_navigation();
        state["capture"] = name.clone().into();
        self.evidence.push(state);
        println!("navigation review: {name}");
    }
}
