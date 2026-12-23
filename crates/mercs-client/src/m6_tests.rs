use super::*;
use mercs_campaign::{
    progression::ResourceSource,
    salvage::{Candidate, Recovery},
};

#[test]
#[ignore = "needs original MW2.PRJ and installed salvage.mw2"]
fn recovery_loads_real_records_and_the_stock_chassis_corpus() {
    let path = PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = Archive::open(std::fs::read(&path).unwrap()).unwrap();
    let mut loaded = 0;
    let mut parts = 0;
    for row in &mercs_campaign::catalog::CHASSIS {
        if row.tonnage <= 0 {
            continue;
        }
        let key = format!("{}00", row.key);
        if archive.mek(&format!("{key}STD")).is_none() {
            println!("RECOVERY stock absent: {key}");
            continue;
        }
        let record = Recovery {
            chassis: key,
            label: String::new(),
            sections: [[0; 3]; 8],
            rolls: [99; 96],
            gift: true,
            company: None,
            name: None,
        };
        let candidate = Candidate::from_record(&record, 0, &archive)
            .expect("a resolvable stock Mech must not disappear because of its ammo namespace");
        assert!(candidate.storable);
        assert!(candidate.parts.iter().all(|p| p.item.catalog_index >= 0));
        parts += candidate.parts.len();
        loaded += 1;
    }
    assert!(loaded >= 55 && parts >= 100);
    println!("RECOVERY census: {loaded} stock configurations, {parts} recoverable groups");
    let bytes = std::fs::read(path.parent().unwrap().join("salvage.mw2")).unwrap();
    let count = i32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 4 + count * 0x453);
    let text = |b: &[u8]| {
        String::from_utf8_lossy(&b[..b.iter().position(|&b| b == 0).unwrap_or(b.len())])
            .into_owned()
    };
    let mut actual = 0;
    for (index, b) in bytes[4..].chunks_exact(0x453).enumerate() {
        let word = |offset| i32::from_le_bytes(b[offset..offset + 4].try_into().unwrap());
        let record = Recovery {
            chassis: text(&b[..25]),
            label: text(&b[25..83]),
            sections: std::array::from_fn(|s| std::array::from_fn(|v| word(83 + s * 40 + v * 4))),
            rolls: std::array::from_fn(|i| word(83 + 640 + i * 4) as u16),
            gift: false,
            company: None,
            name: None,
        };
        if let Some(candidate) = Candidate::from_record(&record, index, &archive) {
            println!(
                "RECOVERY installed record {index}: {} parts / storable {}",
                candidate.parts.len(),
                candidate.storable
            );
            actual += 1;
        }
    }
    assert_eq!(actual, count, "every installed salvage record must resolve");
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn pending_salvage_and_crest_survive_shell_install_save_and_accept_once() {
    let archive =
        Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
    let root = std::env::temp_dir().join(format!("mercs-m6-save-{}", std::process::id()));
    let store = SaveStore::new(root);
    let mut shell = Shell::new(store.clone());
    prepare_m6_review(&mut shell, &archive);
    let mut file = mercs_campaign::save::SaveFile::new(
        shell.career.take().unwrap(),
        shell.ruleset,
        shell.contract.take(),
    );
    file.unknown.push(mercs_campaign::save::Chunk {
        tag: *b"MODX",
        body: vec![1, 2, 3],
    });
    shell.install(file.clone());
    shell.open_saves();
    shell.set_slot_name("M6_roundtrip");
    shell.save_here();
    let saved = store.load("M6_roundtrip").unwrap();
    assert_eq!(saved.unknown, file.unknown);
    assert_eq!(saved.career, file.career);
    shell.install(saved);
    assert!(shell.has_salvage());
    shell.launch();
    assert!(
        shell.has_salvage(),
        "launch cannot discard unresolved recovery"
    );
    shell.accept_offer(&archive);
    assert_eq!(shell.screen, mercs_shell::Screen::Salvage);
    let first = shell.view(&archive);
    shell.cancel_salvage();
    shell.open_salvage(&archive);
    assert_eq!(shell.view(&archive), first, "no reroll on reopen");
    let before = shell.career.as_ref().unwrap().balance;
    shell.store_salvage();
    shell.accept_salvage_leaving_the_rest();
    assert_eq!(shell.career.as_ref().unwrap().balance, before);
    let accepted = store.load(mercs_shell::saves::AUTOSAVE).unwrap();
    assert!(accepted.career.pending_salvage.is_empty());
    assert_eq!(accepted.unknown, file.unknown);
    shell.accept_salvage();
    assert_eq!(shell.career.as_ref(), Some(&accepted.career));
}

/// **Pending salvage survives a quit and a relaunch** (flight 1's item the
/// owner did not fly). The owner's `Before_Mission_Assault` wins `Wol1Cam1`
/// with two wrecks pending. It leaves SALVAGE RECOVERY by BACK / DISCARD
/// PICKS with a pick made, and each relaunch is a new `Shell` over the same
/// folder, loading through LOAD: first the autosave, then a named slot.
#[test]
#[ignore = "needs original MW2.PRJ and MW2SHELL.DLL; uses the owner's Before_Mission_Assault in MERCS_SAVES when there, else flies its own career to the Starport"]
fn pending_salvage_survives_a_quit_and_relaunch_from_the_autosave() {
    use mercs_shell::saves::AUTOSAVE;
    use mercs_shell::{Screen, shell::PILOT_ALIVE};
    let path = PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let archive = Archive::open(std::fs::read(&path).unwrap())
        .unwrap()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let root = std::env::temp_dir().join(format!("mercs-salvage-restart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = SaveStore::new(root.clone());
    // The owner's save when MERCS_SAVES holds it; the archive suite has none,
    // so it flies the same career to the same board itself: the company at the
    // Starport after sig3cam1, Wol1Cam1 offered (what `Before_Mission_Assault`
    // was, less the four Mechs bought for the owner).
    let owner = std::env::var("MERCS_SAVES")
        .ok()
        .map(|dir| SaveStore::new(PathBuf::from(dir)))
        .and_then(|owner| owner.load("Before_Mission_Assault").ok());
    let start = match owner {
        Some(file) => {
            store.save("Before_Mission_Assault", &file).unwrap();
            "Before_Mission_Assault"
        }
        None => {
            crate::checklist_saves::starport_career(&archive, &store, "Starport_Wol1Cam1")
                .expect("the career flies to the Starport");
            "Starport_Wol1Cam1"
        }
    };
    let relaunch = |slot: &str| {
        let mut shell = Shell::new(store.clone());
        shell.open_saves();
        let index = store
            .slots()
            .iter()
            .position(|s| s.slot == slot)
            .unwrap_or_else(|| panic!("no {slot} slot"));
        shell.select_slot(index);
        assert!(
            matches!(shell.load_selected(), Effect::Loaded(_)),
            "{slot}: {:?}",
            shell.notice
        );
        shell
    };
    // The list under every filter: all parts, then each category.
    let salvage = |shell: &mut Shell| {
        std::iter::once(None)
            .chain(mercs_shell::shell::SALVAGE_PART_CATEGORIES.map(Some))
            .map(|filter| {
                shell.salvage_filter(filter);
                match shell.view(&archive) {
                    View::Salvage(view) => view,
                    _ => panic!("not on SALVAGE RECOVERY: {:?}", shell.screen),
                }
            })
            .collect::<Vec<_>>()
    };
    let bridge_labels = |shell: &mut Shell| {
        fn texts(shapes: &[egui::epaint::Shape], out: &mut Vec<String>) {
            for shape in shapes {
                match shape {
                    egui::epaint::Shape::Vec(inner) => texts(inner, out),
                    egui::epaint::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                    _ => {}
                }
            }
        }
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let mut out = Vec::new();
        for _ in 0..2 {
            let shapes: Vec<_> = context
                .run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1920.0, 1080.0),
                        )),
                        ..Default::default()
                    },
                    |context| super::screens::draw(context, shell, &archive, &mut None, &mut None),
                )
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            out.clear();
            texts(&shapes, &mut out);
        }
        out
    };

    // The flight: Wol1Cam1 won, two wrecks recovered, from the owner's save.
    let mut shell = relaunch(start);
    if !shell.deployed() {
        crate::checklist_saves::to_the_story_briefing(&archive, &mut shell)
            .expect("the story contract's briefing");
    }
    shell.accept_offer(&archive);
    let Effect::Launch(launch) = shell.launch() else {
        panic!("no launch: {:?}", shell.notice);
    };
    let definition = shell.contract.as_ref().unwrap().definition.clone();
    assert!(definition.eq_ignore_ascii_case("wol1cam1"), "{definition}");
    let config = archive.mek("tbr00std").expect("a Timber Wolf");
    let wreck = |label: &str, destroyed: Option<usize>| mercs_campaign::salvage::Recovery {
        chassis: "tbr00".into(),
        label: label.into(),
        sections: std::array::from_fn(|i| {
            let p = &config.pieces[i];
            if Some(i) == destroyed {
                [0; 3]
            } else {
                [p.armor / 2, p.rear_armor / 2, p.internal]
            }
        }),
        rolls: std::array::from_fn(|i| ((i * 37 + 11) % 100) as u16),
        gift: false,
        company: None,
        name: None,
    };
    let recovery = vec![wreck("Whole wreck", None), wreck("Stripped wreck", Some(2))];
    let resources = assembly::bwd_resources(archive.bytes());
    let settled = shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: crate::checklist_saves::scene_result(&resources, &launch.scene, true),
        handoff: CareerHandoff {
            status: PILOT_ALIVE,
            kills_first: 2,
            kills_second: 0,
        },
        damage: Vec::new(),
        recovery: recovery.clone(),
    });
    assert!(
        matches!(settled, Effect::Saved(_)),
        "settled: {settled:?} {:?}",
        shell.notice
    );
    assert_eq!(shell.career.as_ref().unwrap().pending_salvage, recovery);
    shell.continue_from_debrief(&archive);
    let before = salvage(&mut shell);
    assert_eq!(before[0].wrecks.len(), 2, "{:?}", before[0].wrecks);
    let part = before[0].parts.first().expect("the wrecks offer parts");
    shell.take_salvage(part.candidate, part.code);
    assert_ne!(salvage(&mut shell), before, "the pick registered");
    shell.cancel_salvage();
    drop(shell);

    // Quit, relaunch, LOAD the autosave: the Bridge, salvage still pending.
    let mut shell = relaunch(AUTOSAVE);
    assert_eq!(shell.screen, Screen::Bridge);
    assert_eq!(shell.career.as_ref().unwrap().pending_salvage, recovery);
    assert!(matches!(shell.launch(), Effect::None));
    assert_eq!(
        shell.notice.as_deref(),
        Some("Resolve the previous mission before launching again.")
    );
    shell.notice = None;
    let labels = bridge_labels(&mut shell);
    for label in ["REVIEW SALVAGE", "CONTINUE CONTRACT"] {
        assert!(
            labels.iter().any(|t| t.starts_with(label)),
            "no {label} on the Bridge: {labels:?}"
        );
    }
    shell.open_salvage(&archive);
    assert_eq!(salvage(&mut shell), before, "the same candidates, no pick, no reroll");
    shell.cancel_salvage();

    // SAVE to a named slot, relaunch, and load that.
    shell.set_slot_name("Salvage_Restart");
    assert!(
        matches!(shell.save_here(), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    drop(shell);
    let mut shell = relaunch("Salvage_Restart");
    assert_eq!(shell.screen, Screen::Bridge);
    shell.open_salvage(&archive);
    assert_eq!(salvage(&mut shell), before, "the named slot rerolls nothing");

    // And it still settles once, for nothing.
    let balance = shell.career.as_ref().unwrap().balance;
    assert!(matches!(
        shell.accept_salvage_leaving_the_rest(),
        Effect::Saved(_)
    ));
    assert!(shell.career.as_ref().unwrap().pending_salvage.is_empty());
    assert_eq!(shell.career.as_ref().unwrap().balance, balance);
    println!(
        "SALVAGE RESTART: {} candidates, {} parts, identical across autosave and named slot",
        before[0].wrecks.len(),
        before[0].parts.len()
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// **The salvage screen lists every wreck's parts at once** (the owner's
/// 2026-09-25 redesign): each filter is a slice of the one list, TAKE walks
/// the selection down it, the detail counts the company's stores, and TAKE
/// ALL SHOWN stops where the category limit does.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn salvage_lists_every_wrecks_parts_in_one_view() {
    use mercs_campaign::salvage::{SalvageCategory, TAKE_LIMIT};
    use mercs_shell::shell::SALVAGE_PART_CATEGORIES;
    let archive =
        Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
    let root = std::env::temp_dir().join(format!("mercs-salvage-list-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(root));
    prepare_m6_review(&mut shell, &archive);
    shell.open_salvage(&archive);
    let view = |shell: &Shell| match shell.view(&archive) {
        View::Salvage(view) => view,
        _ => panic!("not on SALVAGE RECOVERY"),
    };
    let all = view(&shell);
    assert_eq!(all.wrecks.len(), 2);
    for wreck in 0..2 {
        assert!(
            all.parts.iter().any(|p| p.candidate == wreck),
            "wreck {wreck} is missing from the one list"
        );
    }
    assert_eq!(
        all.parts.len(),
        all.wrecks.iter().map(|w| w.parts).sum::<usize>()
    );
    assert_eq!(
        all.available,
        all.categories.iter().map(|c| c.available).sum::<usize>()
    );
    assert!(all.wrecks[1].lost.contains(&"Centre torso"));
    for category in SALVAGE_PART_CATEGORIES {
        shell.salvage_filter(Some(category));
        let slice: Vec<_> = all
            .parts
            .iter()
            .filter(|p| p.category == category)
            .cloned()
            .collect();
        assert_eq!(view(&shell).parts, slice, "{category:?}");
    }
    shell.salvage_filter(None);

    // The same part on the other wreck, and what the stores hold of it.
    let (first, second) = (all.parts[0].clone(), all.parts[1].clone());
    let twin = all
        .parts
        .iter()
        .find(|p| p.label == first.label && p.candidate != first.candidate)
        .expect("both Timber Wolves carry the part")
        .clone();
    let held = |shell: &mut Shell| {
        shell.select_salvage_part(twin.candidate, twin.code);
        let v = view(shell);
        assert_eq!(v.parts[v.selected.unwrap()].code, twin.code);
        v.held[0] + v.held[1]
    };
    let stores = held(&mut shell);

    // TAKE from the list: the next part is selected in its place, and the
    // twin's stores count the part taken.
    shell.select_salvage_part(first.candidate, first.code);
    assert_eq!(view(&shell).selected, Some(0));
    shell.take_salvage(first.candidate, first.code);
    let after = view(&shell);
    assert_eq!(after.parts.len(), all.parts.len() - 1);
    assert_eq!(after.selected, Some(0));
    assert_eq!(
        (after.parts[0].candidate, after.parts[0].code),
        (second.candidate, second.code)
    );
    assert_eq!(held(&mut shell), stores + 1);

    // TAKE ALL SHOWN in one category: everything, up to its limit.
    let energy = SalvageCategory::Energy;
    shell.salvage_filter(Some(energy));
    let listed = view(&shell).parts.len();
    let taken = view(&shell)
        .categories
        .iter()
        .find(|c| c.category == energy)
        .unwrap()
        .taken;
    shell.take_all_salvage();
    let done = view(&shell);
    let now = done.categories.iter().find(|c| c.category == energy).unwrap();
    assert_eq!(now.taken, (taken + listed).min(TAKE_LIMIT));
    assert_eq!(done.parts.len(), listed - (now.taken - taken));
    assert!(
        shell.notice.as_deref().is_some_and(|n| n.starts_with("Took")),
        "{:?}",
        shell.notice
    );
    println!(
        "SALVAGE LIST: {} parts on {} wrecks, {listed} energy, {} taken by TAKE ALL",
        all.parts.len(),
        all.wrecks.len(),
        now.taken - taken
    );
}

/// A row of the survivor below: the body of an archive test of another screen's
/// module; a panic of it comes back as the row's failure, named by the row.
fn row(name: &str, body: fn()) -> Option<String> {
    let payload = std::panic::catch_unwind(body).err()?;
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default();
    Some(format!("  {name}: {message}"))
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn m6_incremental_paint_matches_full_paint_across_screens_and_resize() {
    let archive =
        Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
    let mut shell = Shell::new(SaveStore::new(
        std::env::temp_dir().join("mercs-m6-repaint"),
    ));
    prepare_m6_review(&mut shell, &archive);
    let mut host = crate::ui::UiHost::new();
    host.set_reference_height(1080.0);
    let mut previous = None;
    let mut cached = mercs_render::raster::Framebuffer::new(1920, 1080);
    for frame in 0..12 {
        match frame {
            2 => shell.personnel_family(mercs_shell::shell::PersonnelFamily::Support),
            4 => shell.personnel_family(mercs_shell::shell::PersonnelFamily::Company),
            6 => {
                shell.select_tab(mercs_shell::Tab::Hangar);
                shell.select_mech(0);
            }
            8 => {
                shell.open_salvage(&archive);
            }
            10 => shell.salvage_filter(Some(mercs_campaign::salvage::SalvageCategory::Energy)),
            _ => {}
        }
        let size = if frame >= 7 { (960, 600) } else { (1920, 1080) };
        if cached.width != size.0 {
            cached = mercs_render::raster::Framebuffer::new(size.0, size.1);
        }
        let (paint, _) = host.run(size, |context| {
            screens::draw(context, &mut shell, &archive, &mut None, &mut None)
        });
        paint.paint_changed(previous.as_ref(), &mut cached);
        let mut full = mercs_render::raster::Framebuffer::new(size.0, size.1);
        full.clear_transparent();
        paint.paint(&mut full);
        assert_eq!(cached.colour, full.colour, "P4 frame {frame}");
        previous = Some(paint);
    }
    // The other screens' repaints, the same comparison over their own scripted
    // frames (each its own module's body): every row runs, every failing row is
    // named.
    let failed: Vec<String> = [
        row(
            "bay_detail::incremental_hangar_matches_full_paint_during_rotation_selection_and_resize",
            super::screens::bay_detail::tests::incremental_hangar_matches_full_paint_during_rotation_selection_and_resize,
        ),
        row(
            "store_prop_screen::prop_repaint_matches_full_paint_through_motion_family_changes_and_resize",
            super::screens::store_screen::prop::tests::prop_repaint_matches_full_paint_through_motion_family_changes_and_resize,
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    assert!(
        failed.is_empty(),
        "{} of 2 repaint rows failed:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

#[test]
fn file_drop_reaches_the_ui_once() {
    let path = PathBuf::from("company.png");
    let mut host = crate::ui::UiHost::new();
    assert!(host.window_event(&winit::event::WindowEvent::DroppedFile(path.clone())));
    assert!(host.has_input());
    host.run((960, 600), |context| {
        assert_eq!(
            context.input(|i| i.raw.dropped_files[0].path.clone()),
            Some(path.clone())
        )
    });
    host.run((960, 600), |context| {
        assert!(context.input(|i| i.raw.dropped_files.is_empty()))
    });
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn crest_is_visible_through_a_turn_without_changing_original_preview() {
    let archive =
        Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
    let mut shell = Shell::new(SaveStore::new(
        std::env::temp_dir().join("mercs-m6-crest-turn"),
    ));
    prepare_m6_review(&mut shell, &archive);
    let crest = shell.career.as_ref().unwrap().crest.as_ref().unwrap();
    for chassis in ["commando", "timbrwlf"] {
        let original = crate::hangar::MechPreview::build(archive.bytes(), chassis).unwrap();
        let mut owned = crate::hangar::MechPreview::build(archive.bytes(), chassis).unwrap();
        assert!(
            owned.apply_insignia(
                archive.bytes(),
                chassis,
                crate::crest::texture(crest),
                crate::crest::bind
            ) > 0
        );
        let mut visible = 0;
        for step in 0..8 {
            let angle = step as f32 * std::f32::consts::TAU / 8.0;
            let before = original.render((480, 600), angle, usize::MAX, [0; 8]);
            let after = owned.render((480, 600), angle, usize::MAX, [0; 8]);
            let changed = before
                .image
                .colour
                .iter()
                .zip(&after.image.colour)
                .filter(|(a, b)| a != b)
                .count();
            visible += changed;
            println!("CREST {chassis} turn {step}: {changed} changed pixels");
            if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
                std::fs::create_dir_all(&directory).unwrap();
                std::fs::write(
                    PathBuf::from(directory).join(format!("crest-{chassis}-{step}.png")),
                    mercs_render::png::encode_rgba(480, 600, &after.image.colour),
                )
                .unwrap();
            }
            assert_eq!(
                before.image.colour,
                original
                    .render((480, 600), angle, usize::MAX, [0; 8])
                    .image
                    .colour
            );
        }
        assert!(
            visible > 100,
            "{chassis}: imported crest must actually reach visible pixels"
        );
    }
}
