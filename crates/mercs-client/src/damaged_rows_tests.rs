// **Damaged parts as drawn** (ADR 0336): the Mechlab's refusal, a
// wreck stored as a Mech, and the store's two rows of one item; on the desktop and the touch frame, under both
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

/// Whether `words` are drawn whole on the screen in the damaged rows' red.
fn in_sight_red(seen: &Look, words: &str) -> bool {
    seen.texts.iter().any(|t| {
        t.red.contains(words) && t.clip.contains_rect(t.rect) && seen.screen.contains_rect(t.rect)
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
/// the screen says to repair them in the bay. Then the Mech as the lab, the
/// weapon groups, the Hangar, the bay and the launch page show it: each marks
/// what is damaged in the same red, and the bay's REPAIR mends it.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn damaged_rows_a_stored_wreck_keeps_its_damaged_parts_and_says_so() {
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
            // Every part's badge, the picked part's, and the stores' word.
            let mercs_shell::shell::View::Salvage(view) = rig.shell.view(&archive) else {
                panic!("not the salvage screen: {:?}", rig.shell.screen);
            };
            let part = view.parts[0].clone();
            rig.shell.select_salvage_part(part.candidate, part.code);
            let mut seen = rig.settled();
            let mut badges: Vec<String> = Vec::new();
            let mut plain = |seen: &Look| {
                badges.extend(
                    seen.texts
                        .iter()
                        .filter(|t| t.text.contains("DAMAGED") && !t.red.contains("DAMAGED"))
                        .map(|t| t.text.clone()),
                );
                seen.texts
                    .iter()
                    .filter(|t| t.red.contains("DAMAGED"))
                    .count()
            };
            let mut red = plain(&seen);
            if rig.touch() {
                rig.still(&seen, &format!("salvage-parts-{preset}-touch"));
                let at = seen.lowest("WRECKS AND HOLD").expect("the step");
                rig.click_at(at.center());
                seen = rig.settled();
                red += plain(&seen);
            }
            if !badges.is_empty() || red < 3 {
                failures.push(format!(
                    "{preset} {}: {red} damaged in red, not in red: {badges:?}",
                    rig.name
                ));
            }
            let counted = in_sight_red(&seen, " damaged");
            if preset == "Enhanced" {
                rig.still(&seen, &format!("salvage-before-{}", display.name()));
            }
            let had = rig.shell.career.as_ref().unwrap().inventory.len();
            let store = seen.lowest("STORE MECH").expect("STORE MECH");
            rig.click_at(store.center());
            let seen = rig.settled();
            let words = "parts are damaged: repair them in the bay.";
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
            let career = rig.shell.career.as_mut().unwrap();
            career.balance = 50_000_000;
            let at = career.hangar.len() - 1;
            let damaged = career.hangar[at].damaged_parts.len();
            let weapons = career.hangar[at].damaged_weapons();
            if !(counted && told && damaged > 0 && career.inventory.len() == had) {
                failures.push(format!(
                    "{preset} {}: counted {counted}, told {told}, {damaged} damaged, {} more in the stores",
                    rig.name,
                    career.inventory.len() - had
                ));
            }
            if preset != "Enhanced" {
                continue;
            }
            let mut check = |rig: &Rig, seen: &Look, page: &str, words: &str| {
                rig.still(seen, &format!("{page}-{}", display.name()));
                if !in_sight_red(seen, words) {
                    failures.push(format!(
                        "{}: {page} does not say {words:?} in red",
                        rig.name
                    ));
                }
            };
            SHOWN.with_borrow_mut(|shown| *shown = None);
            // The launch page, the player in it.
            let career = rig.shell.career.as_mut().unwrap();
            let (player, mech) = (
                career.player().unwrap().identity.unwrap(),
                career.hangar[at].identity.unwrap(),
            );
            mercs_campaign::personnel::assign(career, player, mech).unwrap();
            let (screen, grounded) = (rig.shell.screen, career.deployment.clone());
            career.deployment.depart("ABOARD".into()).unwrap();
            rig.shell.screen = mercs_shell::Screen::Briefing;
            let seen = rig.settled();
            let words = format!("{weapons} weapons are damaged and will not fire.");
            check(&rig, &seen, "launch", &words);
            rig.shell.screen = screen;
            rig.shell.career.as_mut().unwrap().deployment = grounded;
            // The lab's slots and its groups.
            rig.shell.select_mech(at);
            rig.lab();
            let view = rig.view();
            // The one highest in its section's list, so it is in sight.
            let (slot, section) = view
                .sections
                .iter()
                .filter_map(|s| {
                    let slot = s.criticals.iter().position(|c| c.damaged)?;
                    Some((slot, s.index))
                })
                .min()
                .expect("a damaged weapon");
            rig.shell.select_lab_section(section);
            rig.lab_page(false);
            // The touch list shows two rows: the slot's, scrolled up to.
            if rig.touch() {
                let seen = rig.settled();
                let list = seen.lowest("slot 01").expect("the slots").center();
                rig.wheel(list, -56.0 * (slot / 2) as f32);
            }
            let seen = rig.settled();
            check(&rig, &seen, "lab", "Damaged");
            if let Some(open) = seen.lowest("WEAPON GROUPS").filter(|_| !rig.touch()) {
                rig.click_at(open.center());
                let seen = rig.settled();
                check(&rig, &seen, "groups", "Damaged");
            }
            // The Hangar's loadout.
            rig.shell.select_tab(mercs_shell::Tab::Hangar);
            rig.shell.select_mech(at);
            let seen = rig.settled();
            rig.still(&seen, &format!("hangar-{}", display.name()));
            // The bay, before and after.
            rig.shell.select_tab(mercs_shell::Tab::Repair);
            rig.shell.select_mech(at);
            let mut seen = rig.settled();
            if rig.touch() {
                let parts = seen.lowest("PARTS").expect("the parts' list");
                rig.click_at(parts.center());
                seen = rig.settled();
            } else {
                // The parts are under the order's fold.
                let parts = seen.lowest("REPLACEMENT PARTS").expect("the parts");
                rig.wheel(parts.center(), -400.0);
                seen = rig.settled();
            }
            check(&rig, &seen, "bay", " · Damaged");
            rig.shell
                .repair_scope(mercs_shell::shell::RepairScope::Selected, &archive);
            let seen = rig.settled();
            rig.still(&seen, &format!("bay-repaired-{}", display.name()));
            let left = &rig.shell.career.as_ref().unwrap().hangar[at];
            if !left.damaged_parts.is_empty() {
                failures.push(format!(
                    "{}: not repaired: {:?}",
                    rig.name, rig.shell.notice
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **SELL ONE, SELL FIVE and REPAIR ONE on the row picked**, pressed on the
/// screen by the pointer and the pad: under Enhanced the intact row sells
/// intact copies, and the damaged row is repaired or scrapped at its own
/// price; under Classic the intact row's SELL still takes the damaged copy.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn damaged_rows_the_store_sells_the_row_picked() {
    let archive = archive();
    let mut failures = Vec::new();
    for (preset, ruleset) in BOTH_PRESETS {
        for display in DISPLAYS {
            for input in [Input::Pointer, Input::Pad] {
                // The row (damaged or not), the button, the funds' change and
                // the intact and damaged lasers left of two and one.
                for (row, button, paid, left) in [
                    (false, "SELL ONE", 24_000, (1, 1)),
                    (false, "SELL FIVE", 48_000, (0, 1)),
                    (true, "SELL ONE", 6_000, (2, 0)),
                    (true, "REPAIR ONE", -6_000, (3, 0)),
                ] {
                    // Classic's intact row sells the damaged one first.
                    let (paid, left) = match (preset, row, button) {
                        ("Classic", false, "SELL ONE") => (6_000, (2, 0)),
                        ("Classic", false, "SELL FIVE") => (54_000, (0, 0)),
                        _ => (paid, left),
                    };
                    let mut rig = Rig::new(&archive, display, "sold-row");
                    rig.shell.ruleset = ruleset;
                    stock_copies(&mut rig.shell);
                    rig.shell.career.as_mut().unwrap().balance = 200_000_000;
                    // Both rows in sight.
                    rig.shell
                        .filter_stock("Medium laser".into(), StockFilter::All);
                    if rig.touch()
                        && let Some(at) = rig.settled().lowest("OWNED").map(|r| r.center())
                    {
                        rig.click_at(at);
                    }
                    let line = rig
                        .shell
                        .store_view()
                        .owned
                        .into_iter()
                        .find(|l| l.label == "Medium laser" && (l.condition == "DAMAGED") == row)
                        .expect("the row");
                    rig.shell.select_stock(false, line.key);
                    let seen = rig.settled();
                    let kind = if row { "damaged" } else { "intact" };
                    let name = format!("{preset} {} {input:?}: {kind} {button}", display.name());
                    if input == Input::Pointer && button == "SELL ONE" {
                        rig.still(
                            &seen,
                            &format!("store-{}-{kind}-{}", preset.to_lowercase(), display.name()),
                        );
                    }
                    let shown = format!("+{}", mercs_campaign::debrief::grouped(paid));
                    if button == "SELL ONE" && !in_sight(&seen, &shown[1..]) {
                        failures.push(format!("{name}: {shown} is not on screen"));
                    }
                    if let Err(why) = press_control(
                        &mut rig.host,
                        rig.size,
                        &mut rig.shell,
                        &archive,
                        input,
                        button,
                    ) {
                        failures.push(format!("{name}: {why}"));
                        continue;
                    }
                    let career = rig.shell.career.as_ref().unwrap();
                    let lasers = |damaged| {
                        career
                            .inventory
                            .iter()
                            .filter(|i| {
                                i.class == mercs_campaign::career::ItemClass::Weapon
                                    && i.catalog_index == catalogue_row("aimlas")
                                    && i.damaged == damaged
                            })
                            .count()
                    };
                    let got = (career.balance - 200_000_000, (lasers(false), lasers(true)));
                    println!("sold-row: {name}: {got:?}, {:?}", rig.shell.notice);
                    if got != (paid, left) {
                        failures.push(format!("{name}: {got:?}, not {:?}", (paid, left)));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
