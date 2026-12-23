// Local original-asset evidence; never supplies gameplay ownership or models.
pub fn selftest_shell_roster(bytes: Vec<u8>) {
    use mercs_campaign::progression::ResourceSource;
    use mercs_shell::{Screen, Tab};
    let archive = Archive::open(bytes).expect("archive");
    let out = crate::bundled::review_output("shell-roster");
    std::fs::create_dir_all(&out).unwrap();
    let width = std::env::var("MERCS_SHELL_REVIEW_WIDTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1920);
    let height = std::env::var("MERCS_SHELL_REVIEW_HEIGHT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1080);
    let mut shell = Shell::new(SaveStore::new(out.join("isolated-saves")));
    prepare_store_review(&mut shell, &archive);
    let mut census = Vec::new();
    for row in mercs_campaign::catalog::CHASSIS
        .iter()
        .filter(|r| r.tonnage > 0)
    {
        let chassis = chassis_of(archive.bytes(), row.key, "");
        let preview =
            crate::hangar::MechPreview::build(archive.bytes(), &chassis).expect("catalog preview");
        let (faces, _, _) = preview.shell_geometry();
        let mut low = [f32::MAX; 3];
        let mut high = [f32::MIN; 3];
        for p in faces.iter().flat_map(|f| &f.positions[..f.corners]) {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                low[i] = low[i].min(v);
                high[i] = high[i].max(v);
            }
        }
        let height = (high[1] - low[1]) / 100.;
        let radius = faces
            .iter()
            .flat_map(|f| &f.positions[..f.corners])
            .map(|p| {
                ((p.x - (high[0] + low[0]) * 0.5).powi(2)
                    + (p.z - (high[2] + low[2]) * 0.5).powi(2))
                .sqrt()
                    / 100.
            })
            .fold(0., f32::max);
        assert!(
            height <= 18. && radius <= 9.,
            "{chassis}: {height} m, radius {radius} m"
        );
        // The turning profile: the widest reach from the stand axis in each
        // 0.25 m height band, centred as `Model::upload` centres the model.
        let centre = [(high[0] + low[0]) * 0.5, (high[2] + low[2]) * 0.5];
        let mut profile = vec![0_f32; ((height / 0.25).ceil() as usize).max(1)];
        // The standing profile: the footprint of each band in the axes
        // `Model::upload` gives the model -- local x across the stand, local y
        // along its facing -- as signed bounds `[x0, x1, y0, y1]`, because a
        // Mech reaches further forward than back and the room it has to stand
        // in is a thin slab. A Mech in a line stands still, so this binds
        // where the turning radius above does not.
        let mut box_m = vec![[f32::MAX, f32::MIN, f32::MAX, f32::MIN]; profile.len()];
        for f in faces.iter() {
            let points = &f.positions[..f.corners];
            // Sample the face, not only its corners: long panels reach between them.
            for (i, a) in points.iter().enumerate() {
                let b = &points[(i + 1) % points.len()];
                for k in 0..=8 {
                    let t = k as f32 / 8.;
                    let (x, y, z) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
                    let band = (((y - low[1]) / 100. / 0.25) as usize).min(profile.len() - 1);
                    let reach = ((x - centre[0]).powi(2) + (z - centre[1]).powi(2)).sqrt() / 100.;
                    profile[band] = profile[band].max(reach);
                    let (lx, ly) = ((x - centre[0]) / 100., -(z - centre[1]) / 100.);
                    let b = &mut box_m[band];
                    *b = [b[0].min(lx), b[1].max(lx), b[2].min(ly), b[3].max(ly)];
                }
            }
        }
        census.push(serde_json::json!({"chassis":chassis,"tonnage":row.tonnage,"height_m":height,"rotation_radius_m":radius,"profile_band_m":0.25,"profile_reach_m":profile,"profile_bounds_m":box_m}));
    }
    std::fs::write(
        out.join("chassis-clearance.json"),
        serde_json::to_vec_pretty(&census).unwrap(),
    )
    .unwrap();
    if std::env::var("MERCS_SHELL_CENSUS_ONLY").as_deref() == Ok("1") {
        return;
    }
    let template = shell.career.as_ref().unwrap().hangar[0].clone();
    let mut variants: Vec<_> = mercs_campaign::catalog::CHASSIS
        .iter()
        .filter(|r| r.tonnage >= 20)
        .filter_map(|row| {
            let designation = format!("{}00std", row.key);
            archive
                .mek(&designation)
                .map(|config| (row, designation, config))
        })
        .collect();
    variants.sort_by_key(|(r, _, _)| r.tonnage);
    assert!(variants.len() >= 9);
    let c = shell.career.as_mut().unwrap();
    c.unit_name = "POPULATED BAY REVIEW".into();
    c.hangar.clear();
    let player = c.crew[0].clone();
    c.crew.truncate(1);
    for i in 0..9 {
        let (row, designation, config) = &variants[i * (variants.len() - 1) / 8];
        let mut m = template.clone();
        m.identity = Some(c.allocate_identity());
        m.chassis_key = row.key.into();
        m.designation = designation.clone();
        m.config = config.clone();
        m.repair_levels = Some(mercs_campaign::lab::repair_levels(config));
        m.repair_config = Some(config.clone());
        m.assigned_crew = None;
        if i < 8 {
            if i > 0 {
                let mut p = player.clone();
                p.identity = Some(c.allocate_identity());
                p.name = format!("Review crew {i}");
                p.is_player = false;
                c.crew.push(p);
            }
            c.crew[i].assigned_mech = m.identity;
            m.assigned_crew = c.crew[i].identity;
        }
        c.hangar.push(m);
    }
    shell
        .store()
        .save(
            "Populated Docked",
            &mercs_campaign::save::SaveFile::new(
                shell.career.clone().unwrap(),
                shell.ruleset,
                shell.contract.clone(),
            ),
        )
        .unwrap();
    let mut h = hardware::Hardware::headless(width, height).expect("GPU");
    let mut environment = crate::shell_environment::Environment::default();
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let mut evidence = Vec::new();
    let mut cases = vec![("overview".to_string(), Screen::Hangar, 0, true)];
    for i in 0..9 {
        cases.push((format!("owned-{i}"), Screen::Hangar, i, false));
    }
    for i in [0, 4, 8] {
        cases.push((format!("lab-{i}"), Screen::MechLab, i, false));
    }
    cases.push(("lab-choose".to_string(), Screen::MechLab, 0, false));
    for i in [1, 3, 5, 7] {
        cases.push((format!("crew-page-{i}"), Screen::Hangar, i, true));
    }
    for name in ["market", "empty", "all-assigned", "unseated"] {
        cases.push((name.to_string(), Screen::Hangar, 0, name != "market"));
    }
    let owned_fixture = shell.career.clone();
    for (name, screen, index, overview) in cases {
        shell.career = owned_fixture.clone();
        match name.as_str() {
            "empty" => {
                let c = shell.career.as_mut().unwrap();
                c.hangar.clear();
                for p in &mut c.crew {
                    p.assigned_mech = None;
                }
            }
            "all-assigned" => {
                shell.career.as_mut().unwrap().hangar.truncate(8);
            }
            "unseated" => {
                let id = shell.career.as_ref().unwrap().crew[1].identity.unwrap();
                shell.unassign(id);
            }
            _ => {}
        }
        shell.select_tab(screen.tab().unwrap());
        if screen == Screen::MechLab && name != "lab-choose" {
            shell.choose_lab_mech(index);
        } else {
            shell.select_mech(index);
        }
        if name == "market" {
            shell.select_for_sale(0);
        }
        let start = Instant::now();
        let mut times = Vec::new();
        let mut layer = Framebuffer::new(width, height);
        let mut old = None;
        let mut revision = ui::next_revision();
        loop {
            let ready = environment.prepare(&h, shell.screen, shell.deployed());
            let (paint, _) = host.run((width, height), |ctx| {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("bay-overview"), overview));
                environment.begin_ui(ctx, ready);
                screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                environment.end_ui(ctx);
            });
            if paint.paint_changed(old.as_ref(), &mut layer) {
                revision = ui::next_revision();
            }
            old = Some(paint);
            let tick = Instant::now();
            h.begin_frame([0, 0, 0, 255]).unwrap();
            if ready {
                environment.render(&mut h).unwrap();
            }
            h.frame_boundary();
            h.screen(&layer, revision);
            h.present().unwrap();
            h.wait().unwrap();
            if ready && environment.review_stable() {
                times.push(tick.elapsed().as_secs_f64() * 1000.);
            }
            if times.len() >= 60 {
                break;
            }
            assert!(
                start.elapsed().as_secs() < 90,
                "{name}: {:?}",
                environment.error
            );
        }
        let capture = h.read_back().unwrap();
        let file = format!("{name}-{width}x{height}.png");
        std::fs::write(
            out.join(&file),
            mercs_render::png::encode_rgba(width, height, &capture.colour),
        )
        .unwrap();
        times.sort_by(f64::total_cmp);
        evidence.push(serde_json::json!({"capture":file,"page":shell.bay_roster(&archive).page,
            "actors":environment.review_actor_count(),"resident_rooms":1,"median_render_ms":times[30],"p95_render_ms":times[57],"route_seconds":start.elapsed().as_secs_f64()}));
        println!("roster review: {file}");
    }
    shell.career = owned_fixture;
    let soak_seconds = std::env::var("MERCS_SHELL_SOAK_SECONDS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
        .min(3600);
    if soak_seconds > 0 {
        let started = Instant::now();
        let mut samples = Vec::new();
        let mut frames = 0usize;
        let mut previous_phase = u64::MAX;
        let mut peak_actors = 0;
        let mut layer = Framebuffer::new(width, height);
        let mut old = None;
        let mut revision = ui::next_revision();
        while started.elapsed().as_secs() < soak_seconds {
            let phase = started.elapsed().as_secs() / 3;
            if phase != previous_phase {
                shell.select_tab(if phase % 7 == 6 {
                    Tab::Store
                } else {
                    Tab::Hangar
                });
                shell.select_mech(phase as usize % 9);
                previous_phase = phase;
            }
            let ready = environment.prepare(&h, shell.screen, shell.deployed());
            let (paint, _) = host.run((width, height), |ctx| {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("bay-overview"), phase % 2 == 0));
                environment.begin_ui(ctx, ready);
                screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                environment.end_ui(ctx);
            });
            if paint.paint_changed(old.as_ref(), &mut layer) {
                revision = ui::next_revision();
            }
            old = Some(paint);
            let tick = Instant::now();
            h.begin_frame([0, 0, 0, 255]).unwrap();
            if ready {
                environment.render(&mut h).unwrap();
            }
            h.frame_boundary();
            h.screen(&layer, revision);
            h.present().unwrap();
            h.wait().unwrap();
            if ready && environment.review_stable() {
                samples.push(tick.elapsed().as_secs_f64() * 1000.);
            }
            peak_actors = peak_actors.max(environment.review_actor_count());
            assert!(environment.error.is_none(), "{:?}", environment.error);
            frames += 1;
        }
        samples.sort_by(f64::total_cmp);
        assert!(samples.len() > 600 && peak_actors <= 4);
        std::fs::write(out.join("soak.json"),serde_json::to_vec_pretty(&serde_json::json!({
            "seconds":started.elapsed().as_secs_f64(),"frames":frames,"stable_samples":samples.len(),
            "p95_render_ms":samples[samples.len()*95/100],"median_render_ms":samples[samples.len()/2],
            "peak_drawn_mechs":peak_actors,"errors":0,"navigation_changes":previous_phase+1
        })).unwrap()).unwrap();
    }
    shell.select_tab(Tab::Contracts);
    if shell.contract_to_choose() {
        shell.select_offer(0);
    }
    shell.accept_offer(&archive);
    let departure_ready = Instant::now();
    loop {
        let ready = environment.prepare(&h, shell.screen, shell.deployed());
        host.run((width, height), |ctx| {
            environment.begin_ui(ctx, ready);
            screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
            environment.end_ui(ctx);
        });
        h.begin_frame([0, 0, 0, 255]).unwrap();
        if ready {
            environment.render(&mut h).unwrap();
        }
        h.present().unwrap();
        h.wait().unwrap();
        if ready && environment.review_stable() {
            break;
        }
        assert!(departure_ready.elapsed().as_secs() < 60);
    }
    assert!(matches!(shell.depart(&archive), Effect::Saved(_)));
    assert_eq!(
        environment.media_request(&shell),
        None,
        "departure shutter gates MTO"
    );
    let committed = shell.career.clone();
    let door_start = Instant::now();
    let mut captured = false;
    while environment.departure_door_active() {
        assert!(environment.prepare(&h, shell.screen, shell.deployed()));
        h.begin_frame([0, 0, 0, 255]).unwrap();
        environment.render(&mut h).unwrap();
        h.present().unwrap();
        h.wait().unwrap();
        if !captured
            && door_start.elapsed().as_secs_f64() > crate::shell_navigation::AIM_SECONDS + 0.35
        {
            let frame = h.read_back().unwrap();
            std::fs::write(
                out.join(format!("departure-shutter-{width}x{height}.png")),
                mercs_render::png::encode_rgba(width, height, &frame.colour),
            )
            .unwrap();
            captured = true;
        }
        let _ = environment.media_request(&shell);
        assert!(door_start.elapsed().as_secs() < 3);
    }
    assert!(captured);
    assert_eq!(environment.media_request(&shell), Some("MTO".into()));
    assert_eq!(
        shell.career, committed,
        "door cannot repeat departure effects"
    );
    shell.finish_takeoff();
    assert_eq!(
        environment.media_request(&shell),
        None,
        "skipping cancels the transient gate"
    );
    shell
        .store()
        .save(
            "Populated Deployed",
            &mercs_campaign::save::SaveFile::new(
                shell.career.clone().unwrap(),
                shell.ruleset,
                shell.contract.clone(),
            ),
        )
        .unwrap();
    std::fs::write(
        out.join(format!("review-{width}x{height}.json")),
        serde_json::to_vec_pretty(&evidence).unwrap(),
    )
    .unwrap();
}
