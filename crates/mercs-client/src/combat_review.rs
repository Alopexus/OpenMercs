// Controlled review setup; never used to generate normal career damage or stock.
fn prepare_combat_review(shell: &mut Shell, archive: &Archive) {
    use mercs_campaign::{combat, lab};
    prepare_m7_review(shell, archive);
    shell.repair_selected(archive);
    let mech = &shell.career.as_ref().unwrap().hangar[0];
    let before = mech.config.clone();
    let identity = mech.identity.unwrap();
    let chassis = chassis_of(archive.bytes(), &mech.chassis_key, &mech.designation);
    let mut state =
        assembly::mech_from_config(archive.bytes(), &chassis, &before, &catalog, 4.0).unwrap();
    let weapon = before
        .weapons
        .iter()
        .find(|w| (51..=60).contains(&w.weapon_class))
        .unwrap()
        .equipment_code as u16;
    for slots in &mut state.critical_slots {
        slots.retain(|&c| c != weapon);
    }
    state.empty_ammunition(state.ammunition_loads[0].code);
    state.sections[2].front_armor -= 24.0;
    let config = combat::returned_config(&before, &state);
    assert!(matches!(shell.launch(), Effect::Launch(_)));
    shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: settled_success(1),
        handoff: CareerHandoff {
            status: mercs_shell::shell::PILOT_ALIVE,
            kills_first: 0,
            kills_second: 0,
        },
        recovery: Vec::new(),
        damage: vec![MechDamage {
            grouping: None,
            identity,
            configuration: Some(config),
            sections: [SectionReport::default(); 8],
        }],
    });
    let career = shell.career.as_mut().unwrap();
    career.unit_name = "COMBAT RETURN REVIEW".into();
    career.balance = 20_000_000;
    let quote = lab::repair_plan(career, &career.hangar[0], &before, [true; 8]);
    for need in quote.needs.iter().filter(|n| n.missing) {
        career.inventory.push(mercs_campaign::career::Item {
            class: need.class,
            catalog_index: need.catalog_index,
            value: 20_000,
            installed: None,
            damaged: false,
        });
    }
    shell.contract =
        Some(mercs_campaign::progression::load_definition("bet1cam1", archive).unwrap());
    shell.select_tab(mercs_shell::Tab::Hangar);
    shell.select_bay(BayList::Owned);
}

pub fn make_combat_review(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let root = PathBuf::from("out/combat-review-saves");
    if root.join("Combat_review.mercs").exists() {
        println!("Combat_review exists; left unchanged");
        return;
    }
    let store = SaveStore::new(root);
    let mut shell = Shell::new(store.clone());
    prepare_combat_review(&mut shell, &archive);
    let file = mercs_campaign::save::SaveFile::new(
        shell.career.take().unwrap(),
        shell.ruleset,
        shell.contract.take(),
    );
    println!(
        "Combat review saved at {}",
        store.save("Combat_review", &file).unwrap().display()
    );
}

pub fn selftest_combat_native(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).unwrap();
    let mut shell = Shell::new(SaveStore::new(
        std::env::temp_dir().join(format!("mercs-combat-native-{}", std::process::id())),
    ));
    prepare_combat_review(&mut shell, &archive);
    let mut event_loop = crate::new_event_loop().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut window = None;
    for (tab, name) in [
        (mercs_shell::Tab::Hangar, "combat-hangar"),
        (mercs_shell::Tab::MechLab, "combat-mechlab"),
        (mercs_shell::Tab::Repair, "combat-repair"),
        (mercs_shell::Tab::Hangar, "combat-repaired"),
    ] {
        if name == "combat-repaired" {
            shell.commit_repairs(&archive);
            assert!(
                !shell
                    .repair_view(&archive)
                    .sections
                    .iter()
                    .any(|s| s.damaged)
            );
        }
        shell.select_tab(tab);
        if tab == mercs_shell::Tab::Hangar {
            shell.select_bay(BayList::Owned);
        }
        if tab == mercs_shell::Tab::MechLab {
            shell.choose_lab_mech(shell.selection.mech);
            let section = shell
                .mechlab_view(&archive)
                .sections
                .iter()
                .find(|s| s.criticals.iter().any(|c| c.label.starts_with("Lost ")))
                .unwrap()
                .index;
            shell.select_lab_section(section);
        }
        if tab == mercs_shell::Tab::Repair {
            shell.queue_all_repairs();
            assert!(shell.repair_view(&archive).refusal.is_none());
        }
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.budget = Some(16);
        front.shot = Some(name.into());
        event_loop.run_app_on_screen(&mut front).unwrap();
        assert!(front.presented > 0 && !front.refused);
        println!("{name}: {} presented{}", front.presented, front.traffic());
        window = front.window.take();
    }
}
