// **The Mechlab's rows, slots and cards under the pointer**: the technology
// a fitted part is marked with, two clicks that fit a part and two that take
// it off, and the whole of a section's card selecting it; at 1280x720,
// 1920x1080 and on the touch frame, through real pointer events. Included
// beside `controller_traps_tests.rs`, whose `Rig` it uses.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release lab_cards -- --ignored --test-threads=1 --nocapture
// ```

/// What stands in the laboratory's inventory: a weapon of each technology
/// under one name, their ammunition, and a weapon of two slots.
const CARD_STOCK: [(&str, bool); 7] = [
    ("acmplas", false),
    ("aimplas", false),
    ("aclrm5", false),
    ("ailrm5", false),
    ("aclrm5", true),
    ("ailrm5", true),
    ("ailrm10", false),
];

/// The lab open on the career's first Mech, everything that comes off taken
/// off it, with [`CARD_STOCK`] in the inventory and nothing of the Mech's.
fn bare_lab<'a>(
    archive: &'a Archive,
    display: Display,
    tag: &str,
    ruleset: mercs_campaign::ruleset::Ruleset,
) -> Rig<'a> {
    use mercs_campaign::career::{Item, ItemClass};
    let mut rig = Rig::new(archive, display, tag);
    rig.shell.ruleset = ruleset;
    rig.lab();
    let all: Vec<usize> = (0..8).collect();
    while let Some((section, slot)) = rig.removable(&all) {
        let before = rig.shell.lab_edits().len();
        rig.shell.lab_remove(section, slot);
        assert!(
            rig.shell.lab_edits().len() > before,
            "{:?}",
            rig.shell.notice
        );
    }
    rig.shell.accept_mechlab();
    rig.shell.career.as_mut().unwrap().inventory = CARD_STOCK
        .iter()
        .map(|&(name, ammunition)| Item {
            class: if ammunition {
                ItemClass::Ammunition
            } else {
                ItemClass::Weapon
            },
            catalog_index: catalogue_row(name),
            value: 40_000,
            installed: None,
            damaged: false,
        })
        .collect();
    rig.lab();
    rig
}

/// The inventory's row of `label` in `technology`.
fn stock_of(rig: &Rig, label: &str, technology: &str) -> mercs_shell::shell::LabInventoryLine {
    rig.view()
        .inventory
        .iter()
        .find(|i| i.label == label && i.detail.starts_with(technology))
        .cloned()
        .unwrap_or_else(|| panic!("no {technology} {label} in the inventory"))
}

/// A section that takes `item`.
fn takes(item: &mercs_shell::shell::LabInventoryLine) -> usize {
    item.section_refusals
        .iter()
        .position(Option::is_none)
        .unwrap_or_else(|| panic!("{} fits nowhere: {:?}", item.label, item.section_refusals))
}

impl Rig<'_> {
    /// The lab's page of slots, or of the inventory: two steps of the touch
    /// frame's, one page on the desktop.
    fn lab_page(&mut self, inventory: bool) {
        if self.touch() {
            self.touch_step(usize::from(inventory));
        }
        self.settled();
    }

    /// The inventory's page with only what `words` finds, so its rows are
    /// in sight.
    fn search(&mut self, words: &str) {
        self.host
            .context()
            .data_mut(|d| d.insert_temp(egui::Id::new("lab-stock-search"), words.to_owned()));
        self.lab_page(true);
    }

    /// Clicks at `at`, each in one pass of the host's, as close as a quick
    /// hand's.
    fn quick_clicks(&mut self, at: egui::Pos2, clicks: usize) -> Look {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.host.push_events(vec![egui::Event::PointerMoved(at)]);
        self.look();
        for _ in 0..clicks {
            self.host.push_events(vec![button(true), button(false)]);
            self.look();
        }
        self.host.push_events(vec![egui::Event::PointerGone]);
        self.look()
    }

    /// Where an inventory row's own words are pressed, and where nothing but
    /// the row is.
    fn row_places(&self, item: &mercs_shell::shell::LabInventoryLine) -> [egui::Pos2; 2] {
        if self.touch() {
            let fit = self
                .rect_of(egui::Id::new(("touch-lab-fit", item.index)))
                .expect("the row's FIT");
            [
                egui::pos2(fit.left() - 500.0, fit.center().y),
                egui::pos2(fit.left() - 20.0, fit.bottom() - 6.0),
            ]
        } else {
            let words = self
                .rect_of(egui::Id::new(("lab-stock-item", item.index)))
                .expect("the row's words");
            [
                words.center(),
                egui::pos2(words.left() - 4.0, words.center().y),
            ]
        }
    }

    /// A slot's cell.
    fn slot_cell(&self, section: usize, slot: usize) -> Option<egui::Rect> {
        if self.touch() {
            let minus = self.rect_of(egui::Id::new(("touch-lab-remove", section, slot)))?;
            Some(egui::Rect::from_min_max(
                egui::pos2(minus.left() - 132.0, minus.top()),
                egui::pos2(minus.left() - 8.0, minus.bottom()),
            ))
        } else {
            self.host
                .context()
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot))))
        }
    }
}

/// The slots `label` holds in `section`.
fn slots_of(rig: &Rig, section: usize, label: &str) -> Vec<usize> {
    rig.view().sections[section]
        .criticals
        .iter()
        .filter(|c| c.active && c.label == label)
        .map(|c| c.slot)
        .collect()
}

/// **A fitted part says its technology**, in its slot and in its weapon
/// group's row, in the inventory row's words, and its name is whole beside
/// them.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn lab_cards_a_fitted_part_says_its_technology() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in DISPLAYS {
        for technology in ["Clan", "Inner Sphere"] {
            let mut rig = bare_lab(
                &archive,
                display,
                "technology",
                mercs_campaign::ruleset::Ruleset::ENHANCED,
            );
            let name = rig.name.clone();
            // The touch frame's slot is too narrow for the words.
            let mark = if rig.touch() && technology == "Inner Sphere" {
                "IS"
            } else {
                technology
            };
            let mut check = |ok: bool, why: String| {
                println!("technology: {} {why}", if ok { "ok  " } else { "FAIL" });
                if !ok {
                    failures.push(why);
                }
            };
            for label in ["Medium pulse laser", "LRM 5", "LRM 5 ammo"] {
                let item = stock_of(&rig, label, technology);
                let section = takes(&item);
                rig.shell.lab_place(item.index, section);
                rig.shell.select_lab_section(section);
                rig.lab_page(false);
                let seen = rig.settled();
                let slot = slots_of(&rig, section, label)[0];
                let cell = rig.slot_cell(section, slot).expect("the part's slot");
                let inside: Vec<_> = seen
                    .texts
                    .iter()
                    .filter(|t| cell.contains(t.rect.center()))
                    .collect();
                check(
                    inside
                        .iter()
                        .any(|t| t.text.contains(mark) && cell.contains_rect(t.rect)),
                    format!(
                        "{name}: the {technology} {label}'s slot says {:?}",
                        inside.iter().map(|t| t.text.as_str()).collect::<Vec<_>>()
                    ),
                );
                let whole = inside.iter().find(|t| t.text == label).is_some_and(|t| {
                    let font = crate::ui::font_id(&type_ramp::BODY_SMALL);
                    let wide = rig.host.context().fonts(|f| {
                        f.layout_no_wrap(label.to_owned(), font, egui::Color32::WHITE)
                            .size()
                            .x
                    });
                    cell.contains_rect(t.rect) && (rig.touch() || t.rect.width() + 0.5 >= wide)
                });
                check(
                    whole,
                    format!("{name}: {technology} {label}: the name is whole"),
                );
            }
            // The weapon groups' rows.
            if rig.touch() {
                rig.touch_step(4);
            } else {
                let at = rig.settled().lowest("WEAPON GROUPS").expect("the button");
                rig.click_at(at.center());
            }
            let seen = rig.settled();
            for label in ["Medium pulse laser #", "LRM 5 #"] {
                let row = seen
                    .texts
                    .iter()
                    .find(|t| t.text.starts_with(label) && t.clip.contains_rect(t.rect));
                let Some(row) = row else {
                    check(false, format!("{name}: no {label} in the weapon groups"));
                    continue;
                };
                let beside: Vec<_> = seen
                    .texts
                    .iter()
                    .filter(|t| (t.rect.center().y - row.rect.center().y).abs() < 28.0)
                    .filter(|t| t.rect.left() >= row.rect.left() - 1.0 && t.text != row.text)
                    .filter(|t| t.clip.contains_rect(t.rect))
                    .map(|t| t.text.as_str())
                    .collect();
                check(
                    beside.iter().any(|t| t.contains(technology)),
                    format!("{name}: {technology} {label}'s group row says {beside:?}"),
                );
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Two clicks fit a row's part and two take a fitted one off**, one edit
/// each, wherever on the row or the slot they land; one click, or two slow
/// ones, do neither and move nothing. What cannot be done says why in the
/// notice, FIT and `−` do only their own work, and an empty slot does
/// nothing.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn lab_cards_two_clicks_fit_and_take_off() {
    let archive = archive();
    let mut failures = Vec::new();
    for (preset, ruleset) in [
        ("Classic", mercs_campaign::ruleset::Ruleset::CLASSIC),
        ("Enhanced", mercs_campaign::ruleset::Ruleset::ENHANCED),
    ] {
        for display in DISPLAYS {
            let mut rig = bare_lab(&archive, display, "two-clicks", ruleset);
            let name = format!("{preset} {}", rig.name);
            let mut check = |ok: bool, why: String| {
                println!("two-clicks: {} {why}", if ok { "ok  " } else { "FAIL" });
                if !ok {
                    failures.push(why);
                }
            };
            let slow = std::time::Duration::from_millis(700);
            for (label, technology, place) in [("LRM 10", "Inner Sphere", 0), ("LRM 5", "Clan", 1)]
            {
                let item = stock_of(&rig, label, technology);
                let section = takes(&item);
                rig.shell.select_lab_section(section);
                rig.search(label);
                let edits = rig.shell.lab_edits().len();
                let at = rig.row_places(&item)[place];
                // Two slow clicks are two single ones.
                for _ in 0..2 {
                    rig.quick_clicks(at, 1);
                    std::thread::sleep(slow);
                }
                check(
                    rig.shell.lab_edits().len() == edits && rig.row_places(&item)[place] == at,
                    format!("{name}: a single click on {label} moves nothing"),
                );
                rig.quick_clicks(at, 2);
                let fitted = slots_of(&rig, section, label);
                check(
                    rig.shell.lab_edits().len() == edits + 1 && !fitted.is_empty(),
                    format!(
                        "{name}: two clicks at {at:?} fit {label}: slots {fitted:?}, notice {:?}",
                        rig.shell.notice
                    ),
                );
                if fitted.is_empty() {
                    rig.shell.lab_place(item.index, section);
                }
                // Off again, from its last slot: the part it belongs to.
                std::thread::sleep(slow);
                rig.lab_page(false);
                let fitted = slots_of(&rig, section, label);
                let edits = rig.shell.lab_edits().len();
                let cell = rig
                    .slot_cell(section, *fitted.last().unwrap())
                    .expect("the slot");
                let at = [
                    cell.left_center() + egui::vec2(40.0, 0.0),
                    cell.min + egui::vec2(3.0, 3.0),
                ][place];
                rig.quick_clicks(at, 1);
                std::thread::sleep(slow);
                check(
                    slots_of(&rig, section, label) == fitted,
                    format!("{name}: a single click leaves {label} fitted"),
                );
                rig.quick_clicks(at, 2);
                let stock = rig
                    .view()
                    .inventory
                    .iter()
                    .filter(|i| i.label == label)
                    .count();
                check(
                    rig.shell.lab_edits().len() == edits + 1
                        && slots_of(&rig, section, label).is_empty()
                        && stock > 0,
                    format!(
                        "{name}: two clicks take {label} off its {} slots: {} edits, left {:?}",
                        fitted.len(),
                        rig.shell.lab_edits().len() - edits,
                        slots_of(&rig, section, label)
                    ),
                );
                if let Some(&slot) = slots_of(&rig, section, label).first() {
                    rig.shell.lab_remove(section, slot);
                }
                std::thread::sleep(slow);
                // The empty slot it left.
                if !rig.touch() {
                    SHOWN.with_borrow_mut(|shown| *shown = None);
                    let edits = rig.shell.lab_edits().len();
                    let seen = rig.quick_clicks(at, 2);
                    check(
                        rig.shell.lab_edits().len() == edits && seen.notice.is_none(),
                        format!("{name}: an empty slot does nothing: {:?}", seen.notice),
                    );
                    std::thread::sleep(slow);
                }
            }
            // A row that does not fit says why.
            let item = rig
                .view()
                .inventory
                .iter()
                .find(|i| i.label == "LRM 10")
                .cloned()
                .expect("the LRM 10");
            let refused = item
                .section_refusals
                .iter()
                .position(Option::is_some)
                .expect("a section that refuses it");
            rig.shell.select_lab_section(refused);
            SHOWN.with_borrow_mut(|shown| *shown = None);
            rig.search("LRM 10");
            let item = stock_of(&rig, "LRM 10", "Inner Sphere");
            let edits = rig.shell.lab_edits().len();
            let at = rig.row_places(&item)[0];
            let seen = rig.quick_clicks(at, 2);
            check(
                rig.shell.lab_edits().len() == edits
                    && item.place_detail.is_some()
                    && seen.notice == item.place_detail
                    && item
                        .place_detail
                        .as_ref()
                        .is_some_and(|why| seen.texts.iter().any(|t| t.text.contains(why))),
                format!(
                    "{name}: refused in section {refused}: notice {:?}, wanted {:?}",
                    seen.notice, item.place_detail
                ),
            );
            std::thread::sleep(slow);
            // A fixed slot says why it stays.
            rig.shell.select_lab_section(2);
            SHOWN.with_borrow_mut(|shown| *shown = None);
            rig.lab_page(false);
            let fixed = rig.view().sections[2]
                .criticals
                .iter()
                .find(|c| c.active && c.code != 0 && c.remove_refusal.is_some())
                .cloned()
                .expect("a fixed slot in the centre torso");
            let edits = rig.shell.lab_edits().len();
            let cell = rig.slot_cell(2, fixed.slot).expect("the fixed slot");
            let seen = rig.quick_clicks(cell.left_center() + egui::vec2(40.0, 0.0), 2);
            check(
                rig.shell.lab_edits().len() == edits
                    && seen.notice.as_deref() == fixed.remove_refusal,
                format!(
                    "{name}: {} stays: {:?}, wanted {:?}",
                    fixed.label, seen.notice, fixed.remove_refusal
                ),
            );
            std::thread::sleep(slow);
            // FIT and `−` answer for themselves alone.
            let item = stock_of(&rig, "LRM 5 ammo", "Clan");
            let section = takes(&item);
            rig.shell.select_lab_section(section);
            // Not the whole name: the box would read as a row of it.
            rig.search("5 ammo");
            let edits = rig.shell.lab_edits().len();
            let fit = rig
                .fit_stop(&item)
                .and_then(|id| rig.rect_of(id))
                .expect("FIT");
            rig.quick_clicks(fit.center(), 1);
            check(
                rig.shell.lab_edits().len() == edits + 1,
                format!("{name}: FIT fits once"),
            );
            std::thread::sleep(slow);
            rig.lab_page(false);
            let slot = slots_of(&rig, section, "LRM 5 ammo")[0];
            let minus = rig
                .slot_stop(section, slot)
                .and_then(|id| rig.rect_of(id))
                .expect("the part's −");
            rig.quick_clicks(minus.center(), 2);
            check(
                rig.shell.lab_edits().len() == edits + 2
                    && slots_of(&rig, section, "LRM 5 ammo").is_empty(),
                format!("{name}: − takes one part off"),
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The whole of a section's card selects it**, not its name alone: its
/// corners, its figures and its rack of slots.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn lab_cards_the_whole_card_selects_its_section() {
    let archive = archive();
    let mut failures = Vec::new();
    for (preset, ruleset) in [
        ("Classic", mercs_campaign::ruleset::Ruleset::CLASSIC),
        ("Enhanced", mercs_campaign::ruleset::Ruleset::ENHANCED),
    ] {
        for display in DISPLAYS {
            let mut rig = bare_lab(&archive, display, "whole-card", ruleset);
            rig.lab_page(false);
            for index in 0..8 {
                let card = if rig.touch() {
                    rig.rect_of(egui::Id::new(("touch-lab-section", index)))
                } else {
                    rig.host
                        .context()
                        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-card-rect", index))))
                }
                .expect("the section's card");
                let inside = card.shrink(4.0);
                for (place, at) in [
                    ("top right", inside.right_top()),
                    ("middle", inside.center()),
                    ("bottom left", inside.left_bottom()),
                    ("bottom right", inside.right_bottom()),
                ] {
                    rig.shell.select_lab_section((index + 1) % 8);
                    rig.quick_clicks(at, 1);
                    let on = rig.view().selected_section;
                    if on != index {
                        failures.push(format!(
                            "{preset} {}: card {index}'s {place} selects {on}",
                            rig.name
                        ));
                    }
                }
            }
            println!(
                "whole-card: {preset} {}: {} failures",
                rig.name,
                failures.len()
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The pictures**: a slot page and the weapon groups with a weapon of
/// each technology, at each size, into `MERCS_TRAPS_STILLS`.
#[test]
#[ignore = "needs original MW2.PRJ and MERCS_TRAPS_STILLS"]
fn lab_cards_stills() {
    if std::env::var_os("MERCS_TRAPS_STILLS").is_none() {
        return;
    }
    let archive = archive();
    for display in DISPLAYS {
        let mut rig = bare_lab(
            &archive,
            display,
            "card-stills",
            mercs_campaign::ruleset::Ruleset::ENHANCED,
        );
        for (label, technology) in [
            ("Medium pulse laser", "Clan"),
            ("Medium pulse laser", "Inner Sphere"),
            ("LRM 5", "Clan"),
            ("LRM 5", "Inner Sphere"),
            ("LRM 5 ammo", "Clan"),
            ("LRM 5 ammo", "Inner Sphere"),
        ] {
            let item = stock_of(&rig, label, technology);
            rig.shell.lab_place(item.index, 3);
            assert!(
                rig.shell.notice.is_none(),
                "{label}: {:?}",
                rig.shell.notice
            );
        }
        rig.shell.select_lab_section(3);
        rig.lab_page(false);
        let seen = rig.settled();
        rig.still(&seen, &format!("slots-{}", display.name()));
        if rig.touch() {
            rig.touch_step(1);
            let seen = rig.settled();
            rig.still(&seen, &format!("inventory-{}", display.name()));
            rig.touch_step(4);
        } else {
            let at = rig.settled().lowest("WEAPON GROUPS").expect("the button");
            rig.click_at(at.center());
        }
        let seen = rig.settled();
        rig.still(&seen, &format!("groups-{}", display.name()));
    }
}

/// A lab whose first Mech has lost its arms' armour, with tonnage free.
fn short_of_armour<'a>(
    archive: &'a Archive,
    display: Display,
    tag: &str,
    ruleset: mercs_campaign::ruleset::Ruleset,
) -> Rig<'a> {
    use mercs_campaign::lab::ArmourSide;
    let mut rig = bare_lab(archive, display, tag, ruleset);
    for section in [4, 5] {
        while rig.view().sections[section].front > 1 {
            rig.shell.lab_armour(section, ArmourSide::Front, -1);
        }
    }
    if rig.touch() {
        rig.touch_step(3);
    }
    rig.settled();
    rig
}

/// Its words on this display.
fn fill_words(rig: &Rig) -> &'static str {
    if rig.touch() {
        "ALLOCATE REMAINING"
    } else {
        "ALLOCATE REMAINING ARMOUR"
    }
}

/// **ALLOCATE REMAINING places all the armour the Mech can still take**, by
/// pointer and by pad: the front alone, the sides alike, within the tonnage;
/// then it is dark with its reason; and DISCARD undoes the whole of it.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn lab_cards_the_remaining_armour_is_one_press() {
    let archive = archive();
    let mut failures = Vec::new();
    for (preset, ruleset) in [
        ("classic", mercs_campaign::ruleset::Ruleset::CLASSIC),
        ("enhanced", mercs_campaign::ruleset::Ruleset::ENHANCED),
    ] {
        for display in DISPLAYS {
            for pad in [false, true] {
                let mut rig = short_of_armour(&archive, display, "fill-armour", ruleset);
                let name = format!(
                    "{preset} {} {}",
                    rig.name,
                    if pad { "pad" } else { "pointer" }
                );
                let words = fill_words(&rig);
                let Some(stop) = rig.stop_of(words, false) else {
                    failures.push(format!("{name}: no button in sight"));
                    continue;
                };
                let before = rig.view();
                if pad {
                    match rig.walk(&|rig, _| rig.focus() == Some(stop)) {
                        Ok(_) => {
                            rig.pad(&[MenuNav::Accept]);
                        }
                        Err(seen) => {
                            failures.push(format!("{name}: not reached in {} stops", seen.len()));
                            continue;
                        }
                    }
                } else {
                    let at = rig.rect_of(stop).expect("the button").center();
                    rig.click_at(at);
                }
                let seen = rig.settled();
                let after = rig.view();
                let front = |v: &mercs_shell::shell::MechLabView| -> Vec<i32> {
                    v.sections.iter().map(|s| s.front).collect()
                };
                let rear = |v: &mercs_shell::shell::MechLabView| -> Vec<i32> {
                    v.sections.iter().map(|s| s.rear).collect()
                };
                println!(
                    "fill-armour: {name}: {:?} to {:?}, {} t left",
                    front(&before),
                    front(&after),
                    f64::from(after.remaining) / 100.0
                );
                let (from, to) = (front(&before), front(&after));
                let sides = [(1, 3), (4, 5), (6, 7)]
                    .iter()
                    .all(|&(a, b)| from[a] != from[b] || to[a] == to[b]);
                if after.armour_points <= before.armour_points
                    || rear(&before) != rear(&after)
                    || !sides
                    || after.remaining < 0
                {
                    failures.push(format!(
                        "{name}: {from:?} to {to:?}, {} left",
                        after.remaining
                    ));
                }
                if after.fill_refusal.is_none() || rig.stop_of(words, false) == Some(stop) && !pad {
                    failures.push(format!("{name}: it is not dark: {:?}", after.fill_refusal));
                }
                // The touch frame has no hover: the reason stands on the row.
                if rig.touch()
                    && !after
                        .fill_refusal
                        .is_some_and(|why| seen.texts.iter().any(|t| t.text == why))
                {
                    failures.push(format!("{name}: no reason beside it"));
                }
                rig.shell.discard_mechlab();
                rig.lab();
                let back = rig.view();
                if back.pending || back.armour_points == after.armour_points {
                    failures.push(format!("{name}: DISCARD left {}", back.armour_points));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Its pictures, before the press and after, into `MERCS_TRAPS_STILLS`.
#[test]
#[ignore = "needs original MW2.PRJ and MERCS_TRAPS_STILLS"]
fn lab_cards_armour_stills() {
    if std::env::var_os("MERCS_TRAPS_STILLS").is_none() {
        return;
    }
    let archive = archive();
    for display in DISPLAYS {
        let ruleset = mercs_campaign::ruleset::Ruleset::ENHANCED;
        let mut rig = short_of_armour(&archive, display, "fill-stills", ruleset);
        let seen = rig.settled();
        rig.still(&seen, &format!("armour-before-{}", display.name()));
        rig.shell.lab_fill_armour();
        let seen = rig.settled();
        rig.still(&seen, &format!("armour-after-{}", display.name()));
    }
}

/// **A co-op player takes his parts off by every way there is**: the slot's
/// `−`, two clicks, the pad's X and, on the desktop, a drag to the
/// inventory, in the lab made from what the lobby sends. With the company's
/// hold full they stay, and the screen says it is the hold, and whose to
/// empty.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_co_op_players_parts_come_off_by_every_way() {
    use mercs_campaign::career::{DROPSHIP_CAPACITY_SLOTS, Item, ItemClass};
    let archive =
        Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
    let slow = std::time::Duration::from_millis(600);
    let ammo = Item {
        class: ItemClass::Ammunition,
        catalog_index: catalogue_row("aclrm5"),
        value: 1_000,
        installed: None,
        damaged: false,
    };
    let mut wrong = Vec::new();
    for display in DISPLAYS {
        // The original's hold full, and this one's.
        for stock in [100, 200, DROPSHIP_CAPACITY_SLOTS] {
            let full = stock >= DROPSHIP_CAPACITY_SLOTS;
            for way in ["minus", "two clicks", "X", "drag"] {
                let mut rig = Rig::new(&archive, display, &format!("coop-{stock}-{way}"));
                if way == "drag" && rig.touch() {
                    continue;
                }
                let career = rig.shell.career.clone().unwrap();
                let (mech, hold) = mercs_campaign::save::encode_coop_mech(
                    &career.hangar[0],
                    &vec![ammo.clone(); usize::try_from(stock).unwrap()],
                );
                let (mech, hold) = mercs_campaign::save::decode_coop_mech(&mech, &hold).unwrap();
                let store = SaveStore::new(rig.root.join("coop-lab"));
                rig.shell = Shell::coop_lab(store, "Company", career.balance, mech, hold, Some(0));
                SHOWN.with_borrow_mut(|shown| *shown = None);
                let view = rig.view();
                // The weapon nearest the top of its list, so it is in sight.
                let (section, part) = view
                    .sections
                    .iter()
                    .flat_map(|s| s.criticals.iter().map(move |c| (s.index, c.clone())))
                    .filter(|(_, c)| c.active && (1..7000).contains(&c.code))
                    .min_by_key(|(_, c)| c.slot)
                    .expect("a weapon");
                rig.shell.select_lab_section(section);
                rig.lab_page(false);
                let cell = rig.slot_cell(section, part.slot).expect("the slot");
                let on = cell.left_center() + egui::vec2(40.0, 0.0);
                let seen = match way {
                    "minus" | "X" => {
                        let stop = rig.slot_stop(section, part.slot);
                        match (way, stop.and_then(|id| Some((id, rig.rect_of(id)?)))) {
                            ("minus", Some((_, rect))) => rig.click_at(rect.center()),
                            (_, Some((id, _))) => {
                                rig.put_focus(id);
                                rig.pad(&[MenuNav::West])
                            }
                            // Dark: the pad and the pointer have the words.
                            _ => rig.look(),
                        }
                    }
                    "two clicks" => rig.quick_clicks(on, 2),
                    _ => {
                        let button = |pos, pressed| egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        };
                        let row = egui::Id::new(("lab-stock-item", view.inventory[0].index));
                        let to = rig.rect_of(row).expect("the inventory").center();
                        for events in [
                            vec![egui::Event::PointerMoved(on)],
                            vec![button(on, true)],
                            vec![egui::Event::PointerMoved(on - egui::vec2(60.0, 0.0))],
                            vec![egui::Event::PointerMoved(to)],
                            vec![button(to, false)],
                            vec![egui::Event::PointerGone],
                        ] {
                            rig.host.push_events(events);
                            rig.look();
                        }
                        rig.look()
                    }
                };
                let name = format!("{} hold {stock}, {way}", rig.name);
                let off = rig.shell.lab_edits().len() == 1
                    && !rig.view().sections[section]
                        .criticals
                        .iter()
                        .any(|c| c.code == part.code);
                if off == full {
                    wrong.push(format!(
                        "{name}: {} {}: {:?}",
                        part.label,
                        if off { "came off" } else { "stayed" },
                        seen.notice
                    ));
                }
                let told = seen
                    .texts
                    .iter()
                    .any(|t| t.text.contains("The company's hold is full"));
                if told != full {
                    wrong.push(format!("{name}: says the hold is full: {told}"));
                }
                if way == "two clicks" && full {
                    rig.still(&seen, &format!("coop-hold-full-{}", display.name()));
                    let bar = seen.notice.as_deref().unwrap_or_default();
                    if !bar.contains("The company's hold is full") {
                        wrong.push(format!("{name}: the bar says {bar:?}"));
                    }
                }
                std::thread::sleep(slow);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
