// **Damaged parts as drawn** (ADR 0336): the Mechlab's refusal, and a
// wreck stored as a Mech; on the desktop and the touch frame, under both
// presets. Included beside `controller_traps_tests.rs`, whose `Rig` it uses.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release damaged_rows -- --ignored --test-threads=1 --nocapture
// ```

const BOTH_PRESETS: [(&str, mercs_campaign::ruleset::Ruleset); 2] = [
    ("Classic", mercs_campaign::ruleset::Ruleset::CLASSIC),
    ("Enhanced", mercs_campaign::ruleset::Ruleset::ENHANCED),
];

/// Whether `words` are drawn whole on the screen.
fn in_sight(seen: &Look, words: &str) -> bool {
    seen.texts.iter().any(|t| {
        t.text.contains(words) && t.clip.contains_rect(t.rect) && seen.screen.contains_rect(t.rect)
    })
}

/// The lab with an intact medium laser's row and a damaged one's in sight,
/// and the damaged row.
fn lab_with_a_damaged_laser<'a>(
    archive: &'a Archive,
    display: Display,
    ruleset: mercs_campaign::ruleset::Ruleset,
) -> (Rig<'a>, mercs_shell::shell::LabInventoryLine) {
    let mut rig = lab_with_copies(archive, display, "damaged-rows");
    rig.shell.ruleset = ruleset;
    rig.search("Medium laser");
    let item = rig
        .view()
        .inventory
        .into_iter()
        .find(|i| i.damaged)
        .expect("the damaged laser's row");
    (rig, item)
}

/// **Two clicks on a damaged part's row fit nothing, and the bar says to
/// repair it in the Store.**
#[test]
#[ignore = "needs original MW2.PRJ"]
fn damaged_rows_the_lab_names_the_repair() {
    let archive = archive();
    let mut failures = Vec::new();
    for (preset, ruleset) in BOTH_PRESETS {
        for display in DISPLAYS {
            let (mut rig, item) = lab_with_a_damaged_laser(&archive, display, ruleset);
            let edits = rig.shell.lab_edits().len();
            let at = rig.row_places(&item)[0];
            let told = rig.quick_clicks(at, 2).notice;
            let seen = rig.settled();
            let why = "This part is damaged. Repair it in the Store first.";
            // The desktop bar's words are laid out from the right, so their
            // box says nothing of where they stand; the still does.
            let drawn = seen.texts.iter().any(|t| t.text.contains(why));
            let ok = rig.shell.lab_edits().len() == edits && told.as_deref() == Some(why) && drawn;
            println!(
                "damaged-rows: {preset} {}: notice {told:?}, {ok}",
                display.name()
            );
            if !ok {
                failures.push(format!("{preset} {}: {told:?}", rig.name));
            }
            if preset == "Enhanced" {
                rig.still(&seen, &format!("lab-damaged-{}", display.name()));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **STORE MECH on a wreck with damaged parts**: its line counts them, and
/// the screen says they went to the stores, damaged.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn damaged_rows_a_stored_wreck_says_where_its_damaged_parts_went() {
    let archive = archive();
    let mut failures = Vec::new();
    for (preset, ruleset) in BOTH_PRESETS {
        for display in DISPLAYS {
            let mut rig = Rig::new(&archive, display, "stored-wreck");
            rig.shell.ruleset = ruleset;
            rig.shell.career.as_mut().unwrap().pending_salvage =
                vec![mercs_campaign::salvage::Recovery {
                    chassis: "tbr00".into(),
                    label: "Timber Wolf".into(),
                    sections: [[20, 5, 20]; 8],
                    // Every part damaged; ammunition is whole at this roll.
                    rolls: [50; 96],
                    gift: false,
                    company: None,
                    name: None,
                }];
            rig.shell.open_salvage(&archive);
            if rig.touch() {
                let at = rig.settled().lowest("WRECKS AND HOLD").expect("the step");
                rig.click_at(at.center());
            }
            let seen = rig.settled();
            let counted = in_sight(&seen, " damaged");
            if preset == "Enhanced" {
                rig.still(&seen, &format!("salvage-before-{}", display.name()));
            }
            let had = rig.shell.career.as_ref().unwrap().inventory.len();
            let store = seen.lowest("STORE MECH").expect("STORE MECH");
            rig.click_at(store.center());
            let seen = rig.settled();
            let words = "damaged parts in the Store";
            let clear = !rig.touch()
                || seen
                    .texts
                    .iter()
                    .filter(|t| t.text.contains(words))
                    .all(|t| {
                        ["touch-salvage-reset", "touch-salvage-accept"]
                            .iter()
                            .filter_map(|id| rig.rect_of(egui::Id::new(*id)))
                            .all(|button| !button.intersects(t.rect))
                    });
            let told = in_sight(&seen, words) && clear;
            if preset == "Enhanced" {
                rig.still(&seen, &format!("salvage-stored-{}", display.name()));
            }
            println!(
                "stored-wreck: {preset} {}: counted {counted}, told {told}, {:?}",
                display.name(),
                rig.shell.notice
            );
            rig.shell.accept_salvage_leaving_the_rest();
            let stores = &rig.shell.career.as_ref().unwrap().inventory;
            let damaged = stores[had..].iter().filter(|i| i.damaged).count();
            if !(counted && told && damaged > 0 && damaged == stores.len() - had) {
                failures.push(format!(
                    "{preset} {}: counted {counted}, told {told}, {damaged} damaged of {}",
                    rig.name,
                    stores.len() - had
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
