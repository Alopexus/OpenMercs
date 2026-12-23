// ----------------------------------------------------------------- Repair

// **Board 3's Repair** (lane wr10-touch8; included by `shell_touch.rs`):
// the Mechs down the left (280, rows of 56, a condition word on each);
// SECTIONS / PARTS at the head with the hint and REPAIR THIS MECH; in
// SECTIONS the eight sections as whole-row toggles of 48 in two columns
// (tick, section, condition, cost; decision 5), in PARTS the replacement
// parts and what each one-press repair would do; in the bar REPAIR
// PILOTED, REPAIR ALL, CLEAR QUEUE, the readout (FUNDS, REPAIRS, AFTER) and
// REPAIR QUEUED SECTIONS. Every press is an `Act` that
// `screens::touch_page` applies with the desktop page's own `Shell` call
// (`repair_screen.rs`: `select_mech`, `queue_repair_section`,
// `abandon_repairs`, `commit_repairs`, `repair_scope`); the words and
// figures are the desktop page's own (`repair_screen::price`, `quote_line`,
// `primary`, `tint`, `state`).

/// The touch Repair's mode (a context key): 0 SECTIONS, 1 PARTS.
pub(super) const REPAIR_PARTS: &str = "touch-repair-parts";

/// The sections as the board draws them, two columns of four: the Mech's
/// right side on the left (Head, Right arm, Right torso, Right leg), its
/// centre and left on the right (Centre torso, Left arm, Left torso, Left
/// leg); the MechLab's grid (`LAB_GRID`), by the shell's section index.
const REPAIR_GRID: [[usize; 2]; 4] = LAB_GRID;

/// The Mech row's condition: the words and their ink, by the desktop row's
/// rule (its price is its REPAIR THIS MECH's; a section the company has no
/// stock for is left out, and the row says so).
fn repair_row_words(
    view: &mercs_shell::shell::RepairView,
    mech: &mercs_shell::shell::MechLine,
    quote: Option<&mercs_shell::shell::BulkRepair>,
) -> (String, theme::Colour) {
    match quote {
        Some(quote) if quote.available() => (
            format!(
                "DAMAGED · {} to full{}",
                repair_screen::price(view, quote.charge),
                if quote.short.is_empty() {
                    ""
                } else {
                    " · PART MISSING"
                }
            ),
            palette::AMBER,
        ),
        Some(quote) if !quote.refused.is_empty() => ("CANNOT REPAIR".into(), palette::MONEY_NEG),
        _ if mech.damaged => ("DAMAGED".into(), palette::AMBER),
        _ => ("INTACT".into(), palette::MONEY_POS),
    }
}

/// **A section's toggle row** (decision 5: the desktop's 10-unit tick made
/// the whole row of 48): the tick (22), the section's name (16 condensed)
/// over its figures (front / rear / structure, now → full, 12 mono), the
/// condition word in its tint and the cost (or NO STOCK) at the right. An
/// intact section not queued takes nothing and is no pad stop, as the
/// desktop's tick is disabled; a ticked row has the amber tint.
fn repair_toggle(
    ui: &mut Ui,
    id: egui::Id,
    rect: egui::Rect,
    section: &mercs_shell::shell::RepairSection,
    condition: mercs_shell::shell::SectionCondition,
    view: &mercs_shell::shell::RepairView,
) -> egui::Response {
    let enabled = section.damaged || section.selected;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = ui::follow_focus(ui.interact(rect, id, sense));
    let name = section.name.to_uppercase();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, section.selected, &name)
    });
    kit::ring_inside(ui.ctx(), id);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let amber = palette::AMBER;
    let fill = if response.is_pointer_button_down_on() {
        egui::Color32::from_white_alpha(36)
    } else if section.selected {
        egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 26)
    } else {
        egui::Color32::from_white_alpha(10)
    };
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        egui::Color32::from_white_alpha(31),
    );
    // The tick.
    let tick = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 21.0, rect.center().y),
        egui::vec2(22.0, 22.0),
    );
    if section.selected {
        painter.rect_filled(tick, 0.0, kit::colour(palette::AMBER));
        painter.line(
            vec![
                tick.left_top() + egui::vec2(5.0, 11.0),
                tick.left_top() + egui::vec2(9.5, 15.5),
                tick.left_top() + egui::vec2(17.0, 7.0),
            ],
            egui::Stroke::new(2.5, kit::colour(palette::ON_AMBER)),
        );
    } else {
        painter.rect_stroke(
            tick,
            0.0,
            egui::Stroke::new(
                1.0,
                if enabled {
                    kit::colour(palette::STROKE_CONTROL)
                } else {
                    egui::Color32::from_white_alpha(31)
                },
            ),
            egui::StrokeKind::Inside,
        );
    }
    // The cost at the right, the condition word before it.
    let (cost, cost_ink) = if !section.damaged {
        ("-".to_owned(), palette::TEXT_MUTED)
    } else if section.short_of_stock && !view.deployed {
        ("NO STOCK".to_owned(), palette::MONEY_NEG)
    } else {
        (repair_screen::price(view, section.charge), palette::TEXT)
    };
    line_mid(
        &painter,
        rect.right() - 10.0,
        rect.center().y,
        &cost,
        kit::size::DATA,
        Face::Mono,
        0.0,
        cost_ink,
        true,
    );
    let word = line_mid(
        &painter,
        rect.right() - 88.0,
        rect.center().y,
        repair_screen::state(condition),
        kit::size::LABEL,
        Face::CondensedLight,
        0.12,
        repair_screen::tint(condition),
        true,
    );
    // The name over the figures, clipped before the condition word.
    let text = painter.with_clip_rect(
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + 40.0, rect.top()),
            egui::pos2(word.left() - 6.0, rect.bottom()),
        )
        .intersect(ui.clip_rect()),
    );
    let ink = if enabled {
        palette::TEXT_TITLE
    } else {
        palette::TEXT_MUTED
    };
    let one = kit::text(&text, &name, kit::size::BUTTON, Face::Condensed, 0.04, None);
    let figures = format!(
        "{}/{}/{} → {}/{}/{}",
        section.current[0],
        section.current[1],
        section.current[2],
        section.target[0],
        section.target[1],
        section.target[2]
    );
    let two = kit::text(&text, &figures, kit::size::LABEL, Face::Mono, 0.0, None);
    let top = rect.center().y - (one.size().y + 1.0 + two.size().y) * 0.5;
    let below = top + one.size().y + 1.0;
    text.galley(egui::pos2(rect.left() + 40.0, top), one, kit::colour(ink));
    text.galley(
        egui::pos2(rect.left() + 40.0, below),
        two,
        kit::colour(if section.damaged {
            palette::TEXT
        } else {
            palette::TEXT_MUTED
        }),
    );
    response
}

/// **Repair** (board 3): see the section's head. The pad starts on the
/// chosen Mech; the parts' text is no stop.
pub(super) fn repair(
    context: &egui::Context,
    view: &mercs_shell::shell::RepairView,
    notice: &Option<String>,
) -> Option<Act> {
    use mercs_shell::shell::{RepairScope, SectionCondition};
    let mut act = None;
    page(context, |ui, frame| {
        let extra = frame.extra();
        let painter = ui.painter().clone();
        let parts = ui
            .ctx()
            .data(|d| d.get_temp::<usize>(egui::Id::new(REPAIR_PARTS)))
            .is_some_and(|mode| mode == 1);
        // The pad starts on the chosen Mech; with none, on SECTIONS.
        let mut start = Some(egui::Id::new(("touch-repair-mode", "SECTIONS")));
        let mech = view.mechs.get(view.selected);
        // The Mechs: rows of 56, whole rows shown, then the bay's count.
        let list = frame.rect(
            kit::MARGIN,
            kit::PAGE_TOP,
            280.0,
            page_height(frame, kit::PAGE_TOP),
        );
        panel_box(&painter, list, palette::PANEL_GLASS, None);
        let rows = egui::Rect::from_min_size(
            list.min + egui::vec2(1.0, 1.0),
            egui::vec2(
                list.width() - 2.0,
                whole_rows(list.height() - 2.0, kit::ROW_TWO),
            ),
        );
        scroll_region(ui, rows, "touch-repair-mechs", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, line) in view.mechs.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(rows.width(), kit::ROW_TWO),
                    egui::Sense::hover(),
                );
                let chosen = index == view.selected;
                let (words, ink) = repair_row_words(view, line, view.quotes.get(index));
                let id = egui::Id::new(("touch-repair-mech", index));
                let title = format!("BAY {} · {}", index + 1, line.display_name);
                if row_two(
                    ui,
                    id,
                    rect,
                    row_title(
                        &title,
                        if chosen {
                            palette::TEXT_TITLE
                        } else {
                            palette::TEXT
                        },
                    ),
                    mono_sub(&words, ink),
                    chosen,
                )
                .clicked()
                {
                    act = Some(Act::RepairPick(index));
                }
                if chosen || index == 0 {
                    start = Some(id);
                }
            }
            let damaged = view.mechs.iter().filter(|m| m.damaged).count();
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    para(
                        ui,
                        &match damaged {
                            0 => format!("All {} Mechs are intact.", view.mechs.len()),
                            1 => format!("1 of {} Mechs needs repair.", view.mechs.len()),
                            n => format!("{n} of {} Mechs need repair.", view.mechs.len()),
                        },
                        kit::size::LABEL,
                        Face::Mono,
                        palette::TEXT_MUTED,
                    );
                    if view.free {
                        para(
                            ui,
                            "Mercenary mode: repairs are free.",
                            kit::size::LABEL,
                            Face::Body,
                            palette::TEXT_MUTED,
                        );
                    }
                });
        });
        // The head: SECTIONS / PARTS, the hint, REPAIR THIS MECH.
        for (is_parts, label, x, width) in [
            (false, "SECTIONS", 312.0, 120.0),
            (true, "PARTS", 440.0, 104.0),
        ] {
            if kit::segment(
                ui,
                egui::Id::new(("touch-repair-mode", label)),
                frame.rect(x, kit::PAGE_TOP, width, 48.0),
                label,
                parts == is_parts,
            )
            .clicked()
            {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new(REPAIR_PARTS), usize::from(is_parts))
                });
            }
        }
        // The hint, or why the commit is refused (the queue's refusal, or
        // what REPAIR THIS MECH would leave), in red (decision 2).
        let warning = if view.pending {
            view.refusal.clone()
        } else {
            view.this_mech
                .short
                .iter()
                .chain(&view.this_mech.refused)
                .next()
                .map(|(name, why)| format!("{name}: {why}"))
        };
        let (hint, hint_ink) = match &warning {
            Some(why) => (why.as_str(), palette::MONEY_NEG),
            None if parts => (
                "What the repair takes, and what each press repairs.",
                palette::TEXT_BODY,
            ),
            None => (
                "Tick to repair only some; the rest stay as they are.",
                palette::TEXT_BODY,
            ),
        };
        let hint_box = frame.rect(552.0, kit::PAGE_TOP, 200.0, 48.0);
        let galley = kit::text(
            &painter,
            hint,
            kit::size::BODY,
            Face::Body,
            0.0,
            Some(hint_box.width()),
        );
        let at = egui::pos2(
            hint_box.left(),
            (hint_box.center().y - galley.size().y * 0.5).max(hint_box.top() - 4.0),
        );
        painter
            .with_clip_rect(hint_box.expand2(egui::vec2(0.0, 4.0)))
            .galley(at, galley, kit::colour(hint_ink));
        if kit::button(
            ui,
            egui::Id::new("touch-repair-this"),
            frame.rect(760.0, kit::PAGE_TOP, 176.0, 48.0),
            "REPAIR THIS MECH",
            Kind::Glass,
            view.this_mech.available(),
        )
        .clicked()
        {
            act = Some(Act::RepairPress(RepairScope::Selected));
        }
        if parts {
            // PARTS: the Mech, the replacement parts, and what each
            // one-press repair would do and leave (the desktop's labels'
            // figures and its warnings, as text).
            let pane = frame.rect(312.0, 160.0, 624.0, 192.0 + extra);
            panel_box(&painter, pane, palette::PANEL_GLASS, None);
            let inside = egui::Rect::from_min_max(
                pane.min + egui::vec2(12.0, 6.0),
                pane.max - egui::vec2(4.0, 1.0),
            );
            scroll_region(ui, inside, "touch-repair-parts", |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(mech) = mech {
                    para(
                        ui,
                        &format!(
                            "{} · {} t · {}",
                            mech.designation,
                            mech.tonnage,
                            mech.pilot.as_deref().unwrap_or("no pilot")
                        ),
                        kit::size::DATA,
                        Face::Mono,
                        palette::TEXT,
                    );
                }
                list_head(ui, "Replacement parts");
                if view.parts.is_empty() {
                    para(
                        ui,
                        "None needed.",
                        kit::size::BODY,
                        Face::Body,
                        palette::TEXT_MUTED,
                    );
                }
                for part in &view.parts {
                    let after = format!(
                        " · {}{} · {} · {}",
                        part.section,
                        if part.missing { " · MISSING" } else { "" },
                        part.source,
                        repair_screen::price(view, part.charge)
                    );
                    para_damage(
                        ui,
                        [&part.label, repair_screen::part_damage(part), &after],
                        kit::size::DATA,
                        Face::Mono,
                        if part.missing {
                            palette::MONEY_NEG
                        } else {
                            palette::TEXT
                        },
                    );
                }
                if view.parts.iter().any(|part| part.missing) {
                    para(
                        ui,
                        if view.deployed { "Sections short of stock receive armour and structure only. Deferred parts cost nothing now." } else { "A section short of stock is left by a one-press repair. Buy the part in the Store to repair it." },
                        kit::size::BODY,
                        Face::Body,
                        palette::TEXT_MUTED,
                    );
                }
                list_head(ui, "One-press repairs");
                for (title, quote) in [
                    ("REPAIR THIS MECH", &view.this_mech),
                    ("REPAIR PILOTED", &view.piloted),
                    ("REPAIR ALL", &view.all),
                ] {
                    para(
                        ui,
                        &format!(
                            "{title} · {} · {}",
                            repair_screen::price(view, quote.charge),
                            repair_screen::quote_line(quote)
                        ),
                        kit::size::DATA,
                        Face::Mono,
                        palette::TEXT,
                    );
                    for (name, why) in quote.short.iter().chain(&quote.refused) {
                        para(
                            ui,
                            &format!("{name}: {why}"),
                            kit::size::BODY,
                            Face::Body,
                            palette::MONEY_NEG,
                        );
                    }
                }
            });
        } else {
            // SECTIONS: the eight toggles, two columns of four.
            for (row, pair) in REPAIR_GRID.iter().enumerate() {
                for (column, index) in pair.iter().enumerate() {
                    let Some(section) = view.sections.iter().find(|s| s.index == *index) else {
                        continue;
                    };
                    let condition = mech
                        .and_then(|mech| mech.sections.get(section.index))
                        .map_or(SectionCondition::Intact, |line| line.condition());
                    let rect = frame.rect(
                        312.0 + column as f32 * 316.0,
                        160.0 + row as f32 * kit::ROW_ONE,
                        308.0,
                        kit::ROW_ONE,
                    );
                    let id = egui::Id::new(("touch-repair-section", section.index));
                    if repair_toggle(ui, id, rect, section, condition, view).clicked() {
                        act = Some(Act::RepairQueue(section.index, !section.selected));
                    }
                }
            }
        }
        // The bar: the one-press repairs, CLEAR QUEUE, the readout and the
        // queue's commit.
        let bar = kit::bottom_bar(ui, *frame, None);
        for (id, label, x, width, scope, quote) in [
            (
                "touch-repair-piloted",
                "REPAIR PILOTED",
                kit::MARGIN,
                152.0,
                RepairScope::Piloted,
                &view.piloted,
            ),
            (
                "touch-repair-all",
                "REPAIR ALL",
                184.0,
                128.0,
                RepairScope::All,
                &view.all,
            ),
        ] {
            if kit::button(
                ui,
                egui::Id::new(id),
                bar.button(x, width),
                label,
                Kind::Glass,
                quote.available(),
            )
            .clicked()
            {
                act = Some(Act::RepairPress(scope));
            }
        }
        if kit::button(
            ui,
            egui::Id::new("touch-repair-clear"),
            bar.button(320.0, 136.0),
            "CLEAR QUEUE",
            Kind::Glass,
            view.pending,
        )
        .clicked()
        {
            act = Some(Act::RepairClear);
        }
        let (_, _, charge) = repair_screen::primary(view);
        let after = view.balance.wrapping_sub(charge);
        kit::readout(
            &painter,
            frame.bottom_rect(464.0, kit::BAR_BUTTON_TOP, 280.0, 48.0),
            &[
                ("FUNDS", figure(view.balance), kit::colour(palette::TEXT)),
                (
                    "REPAIRS",
                    if view.free {
                        "FREE".to_owned()
                    } else {
                        figure(-charge)
                    },
                    kit::colour(if charge > 0 && !view.free {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT
                    }),
                ),
                (
                    "AFTER",
                    figure(after),
                    kit::colour(if after < 0 {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT
                    }),
                ),
            ],
        );
        if kit::button(
            ui,
            egui::Id::new("touch-repair-commit"),
            bar.primary(184.0),
            "REPAIR QUEUE",
            Kind::Primary,
            view.pending && view.refusal.is_none(),
        )
        .clicked()
        {
            act = Some(Act::RepairCommit);
        }
        if let Some(start) = start {
            start_here(ui, start);
        }
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

// -------------------------------------------------------------- Personnel

// **Board 3's Personnel** (lane wr10-touch8): CREW / SUPPORT / COMPANY,
// SEARCH and the counts at the head; YOURS / FOR HIRE over the list (320,
// rows of 56) and the profile beside it (the person, their salary, seat,
// service record and biography) with SEAT, UNSEAT and RELEASE (danger,
// asked once) on YOURS's crew, SELECT SUPPORT and RELEASE on its support;
// SEAT opens the bay's Mechs in the profile's place and a tap seats the
// pilot (decision 7). In the bar VIEW ON OWNED MECH, the page's note and
// HIRE, FOR HIRE's commit. COMPANY: the insignia with REMOVE, and the
// career's records. Every press is an `Act` that `screens::touch_page`
// applies with the desktop page's own `Shell` call (`roster_screen.rs`).

/// The touch Personnel's list (a context key): 0 YOURS, 1 FOR HIRE.
pub(super) const PERSONNEL_HIRE: &str = "touch-personnel-hire";

/// SEAT's list of the bay's Mechs is open (a context key, 1).
pub(super) const PERSONNEL_SEATING: &str = "touch-personnel-seating";

/// RELEASE is being asked (a context key, 1).
pub(super) const PERSONNEL_RELEASE: &str = "touch-personnel-release";

/// The search's words after a key (a context key), for
/// [`Act::PersonnelSearch`]'s `search_personnel`.
pub(super) const PERSONNEL_QUERY: &str = "touch-personnel-query";

/// Whether the touch Personnel shows FOR HIRE: asked of it and offered.
pub(super) fn personnel_hiring(
    context: &egui::Context,
    view: &mercs_shell::shell::PersonnelView,
) -> bool {
    view.can_hire
        && context
            .data(|d| d.get_temp::<usize>(egui::Id::new(PERSONNEL_HIRE)))
            .is_some_and(|mode| mode == 1)
}

/// **The person the profile shows**, the desktop page's rule: the family's
/// selected person (or the hiring hall's), unless the search hides them.
pub(super) fn personnel_person(
    view: &mercs_shell::shell::PersonnelView,
    offered: bool,
) -> Option<&mercs_shell::shell::PersonLine> {
    use mercs_shell::shell::PersonnelFamily;
    let crew = view.family == PersonnelFamily::Crew;
    let query = mercs_campaign::authored::search_key(&view.query);
    let visible = |p: &&mercs_shell::shell::PersonLine| {
        query.is_empty()
            || mercs_campaign::authored::search_key(&p.name).contains(&query)
            || mercs_campaign::authored::search_key(&p.biography).contains(&query)
    };
    if offered {
        let list = if crew {
            &view.offered_crew
        } else {
            &view.offered_support
        };
        list.get(view.selected_offered?).filter(visible)
    } else if crew {
        view.crew.get(view.selected_person).filter(visible)
    } else {
        view.support.get(view.selected_support).filter(visible)
    }
}

/// **The pad's B on RELEASE's ask** is KEEP, not the page's back: answers
/// whether it was taken.
pub(super) fn personnel_ask_back(context: &egui::Context) -> bool {
    let asking = context.data(|d| d.get_temp::<usize>(egui::Id::new(PERSONNEL_RELEASE)));
    if asking == Some(1) {
        context.data_mut(|d| d.remove::<usize>(egui::Id::new(PERSONNEL_RELEASE)));
        context.request_repaint();
    }
    asking == Some(1)
}

/// **Personnel** (board 3): see the section's head. RELEASE asks once
/// first (KEEP safe, RELEASE danger; the desktop's acts at once). The pad
/// starts on the selected person (the first row, or the family's segment
/// with an empty list).
pub(super) fn personnel(
    context: &egui::Context,
    view: &mercs_shell::shell::PersonnelView,
    records: Option<&mercs_campaign::records::CareerRecords>,
    notice: &Option<String>,
) -> Option<Act> {
    let asking = context.data(|d| d.get_temp::<usize>(egui::Id::new(PERSONNEL_RELEASE))) == Some(1);
    if asking {
        match personnel_person(view, false).filter(|p| !p.is_player && p.identity.is_some()) {
            Some(person) => {
                let answer = ask_once(
                    context,
                    "Release",
                    &[
                        &format!("Release {} from the company?", person.name),
                        "Release returns the person to this contract's hiring hall.",
                    ],
                    ("KEEP", Act::PersonKeep),
                    ("RELEASE", Act::PersonRelease),
                    notice,
                );
                if answer.is_some() {
                    context.data_mut(|d| d.remove::<usize>(egui::Id::new(PERSONNEL_RELEASE)));
                }
                return answer.filter(|a| *a != Act::PersonKeep);
            }
            None => context.data_mut(|d| d.remove::<usize>(egui::Id::new(PERSONNEL_RELEASE))),
        }
    }
    let act = personnel_page(context, view, records, notice);
    if act == Some(Act::PersonRelease) {
        context.data_mut(|d| d.insert_temp(egui::Id::new(PERSONNEL_RELEASE), 1usize));
        context.request_repaint();
        return None;
    }
    act
}

/// A person's row's second line: their seat (or COMMANDER, or the support
/// selection) and salary, the desktop row's words.
fn person_sub(person: &mercs_shell::shell::PersonLine, crew: bool) -> String {
    let role = if person.is_player {
        "COMMANDER"
    } else if !crew {
        if person.support_selected {
            "SELECTED"
        } else {
            "SUPPORT"
        }
    } else {
        person.assigned.as_deref().unwrap_or("UNASSIGNED")
    };
    format!("{role} · salary {}", figure(person.salary))
}

/// Personnel's own page, under RELEASE's ask.
fn personnel_page(
    context: &egui::Context,
    view: &mercs_shell::shell::PersonnelView,
    records: Option<&mercs_campaign::records::CareerRecords>,
    notice: &Option<String>,
) -> Option<Act> {
    use mercs_shell::shell::PersonnelFamily;
    let mut act = None;
    page(context, |ui, frame| {
        let extra = frame.extra();
        let painter = ui.painter().clone();
        let crew = view.family == PersonnelFamily::Crew;
        let company = view.family == PersonnelFamily::Company;
        let hiring = !company && personnel_hiring(ui.ctx(), view);
        let mut start = None;
        // The head: the families, SEARCH, the counts.
        let mut x = kit::MARGIN;
        for (family, label, width) in [
            (PersonnelFamily::Crew, "CREW", 104.0),
            (PersonnelFamily::Support, "SUPPORT", 112.0),
            (PersonnelFamily::Company, "COMPANY", 120.0),
        ] {
            let id = egui::Id::new(("touch-personnel-family", label));
            if kit::segment(
                ui,
                id,
                frame.rect(x, kit::PAGE_TOP, width, 48.0),
                label,
                view.family == family,
            )
            .clicked()
            {
                act = Some(Act::PersonnelFamily(family));
            }
            if view.family == family {
                start = Some(id);
            }
            x += width + kit::GAP;
        }
        let bar = kit::bottom_bar(ui, *frame, None);
        if kit::button(
            ui,
            egui::Id::new("touch-personnel-view-mech"),
            bar.button(kit::MARGIN, 208.0),
            "VIEW ON OWNED MECH",
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::ViewOnOwnedMech);
        }
        if company {
            personnel_company(ui, frame, view, records, &mut act);
            if let Some(start) = start {
                start_here(ui, start);
            }
            notice_at(ui.ctx(), frame, notice, false);
            return;
        }
        // SEARCH: the box, its label inside at the top; a tap opens the
        // game's keyboard on it, as the desktop's field.
        let field = frame.rect(x, kit::PAGE_TOP, 288.0, 48.0);
        let under = ui.painter().add(egui::Shape::Noop);
        let mut query = view.query.clone();
        let response = ui.put(
            field,
            egui::TextEdit::singleline(&mut query)
                .id(egui::Id::new("touch-personnel-search"))
                .frame(false)
                .margin(egui::Margin {
                    left: 12,
                    right: 12,
                    top: 16,
                    bottom: 2,
                })
                .min_size(field.size())
                .font(egui::FontId::new(
                    kit::sizes().size(16.0, Face::Body),
                    egui::FontFamily::Name("body-400".into()),
                ))
                .text_color(kit::colour(palette::TEXT))
                .hint_text(RichText::new("a name").color(kit::colour(palette::TEXT_MUTED)))
                .desired_width(field.width())
                .vertical_align(Align::Center),
        );
        let response = ui::follow_focus(response);
        crate::osk::offer(ui.ctx(), &response, "Search personnel", &query, false);
        if response.changed() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(PERSONNEL_QUERY), query.clone()));
            act = Some(Act::PersonnelSearch);
        }
        let open = response.has_focus() || response.is_pointer_button_down_on();
        ui.painter().set(
            under,
            egui::Shape::rect_filled(field, 0.0, kit::colour(palette::FIELD_BLACK)),
        );
        painter.rect_stroke(
            field,
            0.0,
            egui::Stroke::new(
                1.0,
                kit::colour(if open {
                    palette::AMBER
                } else {
                    palette::STROKE_CONTROL
                }),
            ),
            egui::StrokeKind::Inside,
        );
        line(
            &painter,
            field.min + egui::vec2(12.0, 4.0),
            "SEARCH",
            kit::size::LABEL,
            Face::CondensedLight,
            0.12,
            palette::AMBER_DIM,
            None,
        );
        let (owned, offered, capacity) = if crew {
            (&view.crew, &view.offered_crew, view.crew_capacity)
        } else {
            (&view.support, &view.offered_support, view.support_capacity)
        };
        let counts = format!(
            "{} / {} {}\n{} offered · {} open",
            owned.len(),
            capacity,
            if crew { "crew" } else { "support" },
            offered.len(),
            capacity.saturating_sub(owned.len())
        );
        line_mid(
            &painter,
            field.right() + 12.0,
            field.center().y,
            &counts,
            kit::size::LABEL,
            Face::Mono,
            0.0,
            palette::TEXT_MUTED,
            false,
        );
        // YOURS / FOR HIRE (FOR HIRE only where the contract hires).
        for (is_hire, label, x) in [(false, "YOURS", kit::MARGIN), (true, "FOR HIRE", 188.0)] {
            if is_hire && !view.can_hire {
                continue;
            }
            if kit::segment(
                ui,
                egui::Id::new(("touch-personnel-list", label)),
                frame.rect(x, 160.0, 156.0, 48.0),
                label,
                hiring == is_hire,
            )
            .clicked()
            {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new(PERSONNEL_HIRE), usize::from(is_hire));
                    d.insert_temp(egui::Id::new(PERSONNEL_SEATING), 0usize);
                });
            }
        }
        // The list: rows of 56, whole rows shown.
        let query = mercs_campaign::authored::search_key(&view.query);
        let visible = |p: &mercs_shell::shell::PersonLine| {
            query.is_empty()
                || mercs_campaign::authored::search_key(&p.name).contains(&query)
                || mercs_campaign::authored::search_key(&p.biography).contains(&query)
        };
        let (people, chosen) = if hiring {
            (offered, view.selected_offered)
        } else if crew {
            (owned, Some(view.selected_person))
        } else {
            (owned, Some(view.selected_support))
        };
        let list = frame.rect(kit::MARGIN, 216.0, 320.0, 136.0 + extra);
        panel_box(&painter, list, palette::PANEL_GLASS, None);
        let rows = egui::Rect::from_min_size(
            list.min + egui::vec2(1.0, 1.0),
            egui::vec2(
                list.width() - 2.0,
                whole_rows(list.height() - 2.0, kit::ROW_TWO),
            ),
        );
        let mut first = None;
        let mut picked = None;
        scroll_region(ui, rows, ("touch-personnel-rows", crew, hiring), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, person) in people.iter().enumerate().filter(|(_, p)| visible(p)) {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(rows.width(), kit::ROW_TWO),
                    egui::Sense::hover(),
                );
                let selected = Some(index) == chosen;
                let id = egui::Id::new(("touch-person-row", crew, hiring, index));
                let sub = person_sub(person, crew);
                if row_two(
                    ui,
                    id,
                    rect,
                    row_title(
                        &person.name,
                        if selected {
                            palette::TEXT_TITLE
                        } else {
                            palette::TEXT
                        },
                    ),
                    mono_sub(&sub, palette::TEXT_MUTED),
                    selected,
                )
                .clicked()
                {
                    act = Some(Act::PersonPick(hiring, index));
                }
                first.get_or_insert(id);
                if selected {
                    picked = Some(id);
                }
            }
            if !people.iter().any(visible) {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        para(
                            ui,
                            if hiring {
                                "No offered personnel match this view."
                            } else {
                                "No personnel match this view."
                            },
                            kit::size::BODY,
                            Face::Body,
                            palette::TEXT_MUTED,
                        );
                    });
            }
        });
        if let Some(id) = picked.or(first) {
            start = Some(id);
        }
        // The profile, or SEAT's list of the bay's Mechs in its place.
        let panel = frame.rect(352.0, 160.0, 584.0, 192.0 + extra);
        panel_box(&painter, panel, palette::PANEL_GLASS, Some(palette::AMBER));
        let person = personnel_person(view, hiring);
        let seating = crew
            && !hiring
            && person.is_some()
            && ui
                .ctx()
                .data(|d| d.get_temp::<usize>(egui::Id::new(PERSONNEL_SEATING)))
                == Some(1);
        let buttons_top = 296.0 + extra;
        let inside = egui::Rect::from_min_max(
            panel.min + egui::vec2(12.0, 8.0),
            egui::pos2(panel.right() - 4.0, frame.at(0.0, buttons_top - 8.0).y),
        );
        if seating && let Some(person) = person {
            if let Some(first) = personnel_seat_list(ui, frame, view, person, panel, &mut act) {
                start = Some(first);
            }
        } else {
            scroll_region(
                ui,
                inside,
                ("touch-personnel-profile", crew, hiring),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let Some(person) = person else {
                        para(
                            ui,
                            "Select a person.",
                            kit::size::BODY,
                            Face::Body,
                            palette::TEXT_MUTED,
                        );
                        return;
                    };
                    let (top, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Sense::hover(),
                    );
                    let salary = line_mid(
                        ui.painter(),
                        top.right() - 8.0,
                        top.center().y,
                        &format!("salary {}", figure(person.salary)),
                        kit::size::DATA,
                        Face::Mono,
                        0.0,
                        palette::TEXT,
                        true,
                    );
                    line_mid(
                        &ui.painter().with_clip_rect(egui::Rect::from_min_max(
                            top.min,
                            egui::pos2(salary.left() - 8.0, top.bottom()),
                        )),
                        top.left(),
                        top.center().y,
                        &person.name,
                        kit::size::PANEL_TITLE,
                        Face::Condensed,
                        0.0,
                        palette::TEXT_TITLE,
                        false,
                    );
                    if crew {
                        fact(
                            ui,
                            "SEATED",
                            if person.is_player {
                                person.assigned.as_deref().unwrap_or("COMMANDER, no Mech")
                            } else {
                                person.assigned.as_deref().unwrap_or("not seated")
                            },
                            palette::TEXT,
                        );
                    } else if !hiring {
                        fact(
                            ui,
                            "SUPPORT",
                            if person.support_selected {
                                "selected"
                            } else {
                                "not selected"
                            },
                            palette::TEXT,
                        );
                    }
                    if let Some(stats) = &person.records {
                        if !view.history_from_founding {
                            para(
                                ui,
                                "Earlier service history is not recorded.",
                                kit::size::LABEL,
                                Face::Body,
                                palette::TEXT_MUTED,
                            );
                        }
                        para(
                            ui,
                            &format!(
                                "Missions {}   Kills {}   Ejections {}",
                                stats.missions_flown, stats.kills, stats.ejections
                            ),
                            kit::size::DATA,
                            Face::Mono,
                            palette::TEXT,
                        );
                        para(
                            ui,
                            &format!("Repairs charged: {} C-bills", stats.repairs_charged),
                            kit::size::LABEL,
                            Face::Mono,
                            palette::TEXT_MUTED,
                        );
                        if stats.kill_reports < stats.missions_flown
                            || stats.ejection_reports < stats.missions_flown
                        {
                            para(
                                ui,
                                "Some flight observations are unavailable.",
                                kit::size::LABEL,
                                Face::Body,
                                palette::TEXT_MUTED,
                            );
                        }
                    }
                    para(
                        ui,
                        if person.biography.is_empty() {
                            "No biography supplied."
                        } else {
                            &person.biography
                        },
                        kit::size::BODY,
                        Face::Body,
                        palette::TEXT_BODY,
                    );
                    // The company's lance and expenses, the desktop's
                    // assignment panel's text.
                    if crew && !hiring {
                        list_head(ui, "Deploying lance");
                        for slot in &view.deployment {
                            para(
                                ui,
                                &format!(
                                    "{} / {} / {}",
                                    if slot.is_player {
                                        "COMMAND".into()
                                    } else {
                                        format!("WING {}", slot.slot)
                                    },
                                    slot.pilot,
                                    slot.mech.as_deref().unwrap_or("NO MECH")
                                ),
                                kit::size::LABEL,
                                Face::Mono,
                                palette::TEXT,
                            );
                        }
                        para(
                            ui,
                            &format!(
                                "{} Seating replaces the Mech's current pilot.",
                                view.lance_limit.as_deref().unwrap_or(
                                    "The commander and first three assigned crew in roster order deploy."
                                )
                            ),
                            kit::size::LABEL,
                            Face::Body,
                            palette::TEXT_MUTED,
                        );
                    }
                    // Whether a hired aerotech flies the next mission, the
                    // desktop's line.
                    if !crew && !view.support_line.is_empty() {
                        list_head(ui, "Next mission");
                        para(
                            ui,
                            &view.support_line,
                            kit::size::LABEL,
                            Face::Body,
                            palette::TEXT,
                        );
                        if view.support_flies {
                            para(
                                ui,
                                "In the mission: ORDERS, then AERO, STRIKE and RECALL.",
                                kit::size::LABEL,
                                Face::Body,
                                palette::TEXT_MUTED,
                            );
                        }
                    }
                    if !hiring {
                        list_head(ui, "Company expenses");
                        para(
                            ui,
                            &format!(
                                "Salary rate {} · settlement expenses {}",
                                figure(view.salary_rate),
                                figure(view.settlement_expenses)
                            ),
                            kit::size::LABEL,
                            Face::Mono,
                            palette::TEXT,
                        );
                    }
                },
            );
            // The profile's actions: SEAT and UNSEAT (crew) or SELECT
            // SUPPORT (support), and RELEASE, on YOURS.
            if !hiring && let Some(person) = person.filter(|p| p.identity.is_some()) {
                if crew {
                    if kit::button(
                        ui,
                        egui::Id::new("touch-personnel-seat"),
                        frame.rect(368.0, buttons_top, 112.0, 48.0),
                        "SEAT",
                        Kind::Glass,
                        !view.mechs.is_empty(),
                    )
                    .clicked()
                    {
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(egui::Id::new(PERSONNEL_SEATING), 1usize));
                    }
                    if kit::button(
                        ui,
                        egui::Id::new("touch-personnel-unseat"),
                        frame.rect(488.0, buttons_top, 112.0, 48.0),
                        "UNSEAT",
                        Kind::Glass,
                        person.assigned.is_some(),
                    )
                    .clicked()
                    {
                        act = Some(Act::PersonUnseat);
                    }
                } else if kit::button(
                    ui,
                    egui::Id::new("touch-personnel-support"),
                    frame.rect(368.0, buttons_top, 200.0, 48.0),
                    if person.support_selected {
                        "CLEAR SELECTION"
                    } else {
                        "SELECT SUPPORT"
                    },
                    Kind::Glass,
                    view.support_toggle_available,
                )
                .clicked()
                {
                    act = Some(Act::PersonToggleSupport);
                }
                if kit::button(
                    ui,
                    egui::Id::new("touch-personnel-release"),
                    frame.rect(800.0, buttons_top, 120.0, 48.0),
                    "RELEASE",
                    Kind::Danger,
                    view.can_release && !person.is_player,
                )
                .clicked()
                {
                    act = Some(Act::PersonRelease);
                }
            }
        }
        // The bar: the page's note, and HIRE in FOR HIRE.
        let full = owned.len() >= capacity;
        let (note, ink) = if hiring && full {
            (
                "The roster is full. Release someone to hire another.",
                palette::MONEY_NEG,
            )
        } else if hiring {
            (
                "No signing fee. Salaries are included at settlement.",
                palette::TEXT_BODY,
            )
        } else {
            (
                "Release returns the person to this contract's hiring hall.",
                palette::TEXT_BODY,
            )
        };
        let note_right = if hiring { 776.0 } else { 936.0 };
        let note_box = frame.bottom_rect(240.0, kit::BAR_BUTTON_TOP, note_right - 240.0, 48.0);
        let galley = kit::text(
            &painter,
            note,
            kit::size::BODY,
            Face::Body,
            0.0,
            Some(note_box.width()),
        );
        painter.with_clip_rect(note_box).galley(
            egui::pos2(note_box.left(), note_box.center().y - galley.size().y * 0.5),
            galley,
            kit::colour(ink),
        );
        if hiring
            && kit::button(
                ui,
                egui::Id::new("touch-personnel-hire"),
                bar.primary(152.0),
                "HIRE",
                Kind::Primary,
                person.is_some() && !full,
            )
            .clicked()
        {
            act = Some(Act::PersonHire);
        }
        if let Some(start) = start {
            start_here(ui, start);
        }
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

/// **SEAT's list** (decision 7): the bay's Mechs in the profile's place,
/// rows of 56, each with its pilot; a tap seats the person there (the
/// desktop's Mech selection and SEAT in one), CANCEL closes it. Answers
/// the first row, the pad's start.
fn personnel_seat_list(
    ui: &mut Ui,
    frame: &Frame,
    view: &mercs_shell::shell::PersonnelView,
    person: &mercs_shell::shell::PersonLine,
    panel: egui::Rect,
    act: &mut Option<Act>,
) -> Option<egui::Id> {
    let painter = ui.painter().clone();
    line(
        &painter,
        panel.min + egui::vec2(12.0, 10.0),
        &format!("SEAT {} IN", person.name.to_uppercase()),
        kit::size::PANEL_TITLE,
        Face::Condensed,
        0.06,
        palette::TEXT_TITLE,
        Some(panel.width() - 160.0),
    );
    line(
        &painter,
        panel.min + egui::vec2(12.0, 34.0),
        "Seating replaces the Mech's current pilot.",
        kit::size::LABEL,
        Face::Body,
        0.0,
        palette::TEXT_MUTED,
        Some(panel.width() - 160.0),
    );
    if kit::button(
        ui,
        egui::Id::new("touch-personnel-seat-cancel"),
        frame.rect(800.0, 168.0, 120.0, 48.0),
        "CANCEL",
        Kind::Glass,
        true,
    )
    .clicked()
    {
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new(PERSONNEL_SEATING), 0usize));
    }
    let room = panel.bottom() - 1.0 - frame.at(0.0, 224.0).y;
    let rows = egui::Rect::from_min_size(
        egui::pos2(panel.left() + 1.0, frame.at(0.0, 224.0).y),
        egui::vec2(panel.width() - 2.0, whole_rows(room, kit::ROW_TWO)),
    );
    let mut first = None;
    scroll_region(ui, rows, "touch-personnel-seat-rows", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (index, (mech, name, occupant)) in view.mechs.iter().enumerate() {
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(rows.width(), kit::ROW_TWO), egui::Sense::hover());
            let pilot = view
                .crew
                .iter()
                .find(|p| p.identity == *occupant)
                .map_or("No pilot", |p| p.name.as_str());
            let id = egui::Id::new(("touch-personnel-seat-row", index));
            let title = format!("BAY {} · {name}", index + 1);
            if row_two(
                ui,
                id,
                rect,
                row_title(&title, palette::TEXT),
                mono_sub(pilot, palette::TEXT_MUTED),
                false,
            )
            .clicked()
                && mech.is_some()
            {
                *act = Some(Act::PersonSeat(index));
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new(PERSONNEL_SEATING), 0usize));
            }
            first.get_or_insert(id);
        }
    });
    first
}

/// **COMPANY** (decision 6): the insignia, as the desktop shows it, with
/// REMOVE; and the career's records, the desktop's. The typed path, the
/// file drop and the folder browser are the desktop's alone, and the
/// platform's picker (CHOOSE AN IMAGE) is not built.
fn personnel_company(
    ui: &mut Ui,
    frame: &Frame,
    view: &mercs_shell::shell::PersonnelView,
    records: Option<&mercs_campaign::records::CareerRecords>,
    act: &mut Option<Act>,
) {
    let extra = frame.extra();
    let painter = ui.painter().clone();
    let left = frame.rect(kit::MARGIN, 160.0, 440.0, 192.0 + extra);
    panel_box(&painter, left, palette::PANEL_GLASS, Some(palette::AMBER));
    panel_title(&painter, left, "Company insignia");
    let crest = crate::crest::from_context(ui.ctx());
    let image =
        egui::Rect::from_min_size(left.min + egui::vec2(12.0, 44.0), egui::vec2(136.0, 136.0));
    painter.rect_filled(image, 0.0, kit::colour(palette::FIELD_BLACK));
    if let Some(crest) = &crest {
        let key = egui::Id::new(("crest-image", crest.fingerprint()));
        let texture = ui
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(key))
            .unwrap_or_else(|| {
                let texture = ui.ctx().load_texture(
                    "company-insignia",
                    egui::ColorImage::from_rgba_unmultiplied([256, 256], &crest.rgba),
                    egui::TextureOptions::LINEAR,
                );
                ui.ctx().data_mut(|d| d.insert_temp(key, texture.clone()));
                texture
            });
        painter.image(
            texture.id(),
            image,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
    line(
        &painter,
        egui::pos2(image.right() + 12.0, image.top()),
        if crest.is_some() {
            "This career's insignia, on its Mechs. Original files remain untouched."
        } else {
            "No custom insignia. Mechs retain their original markings."
        },
        kit::size::BODY,
        Face::Body,
        0.0,
        palette::TEXT_BODY,
        Some(left.right() - image.right() - 24.0),
    );
    if kit::button(
        ui,
        egui::Id::new("touch-personnel-crest-remove"),
        frame.rect(312.0, 288.0 + extra, 136.0, 48.0),
        "REMOVE",
        Kind::Glass,
        crest.is_some(),
    )
    .clicked()
    {
        *act = Some(Act::CrestRemove);
    }
    // The career's records, the desktop's.
    let right = frame.rect(472.0, 160.0, 464.0, 192.0 + extra);
    reading_pane(
        ui,
        right,
        egui::vec2(12.0, 10.0),
        "touch-personnel-records",
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let Some(records) = records else {
                para(
                    ui,
                    "No career records.",
                    kit::size::BODY,
                    Face::Body,
                    palette::TEXT_MUTED,
                );
                return;
            };
            list_head(ui, "Career records");
            if !records.from_founding {
                para(
                    ui,
                    "Recorded since this save began keeping history. Earlier totals are unknown.",
                    kit::size::LABEL,
                    Face::Body,
                    palette::TEXT_MUTED,
                );
            }
            para(
                ui,
                &match &records.founding {
                    Some(f) => format!(
                        "Founded: {} · {}",
                        f.date.clone().unwrap_or_else(|| f.year.to_string()),
                        f.place.as_deref().unwrap_or("place not specified")
                    ),
                    None => "Founding place and date: not recorded.".into(),
                },
                kit::size::BODY,
                Face::Body,
                palette::TEXT,
            );
            para(
                ui,
                &format!(
                    "Missions flown {} · contracts completed {}\nRepairs charged: {} C-bills",
                    records.missions_flown, records.contracts_completed, records.repairs_charged
                ),
                kit::size::DATA,
                Face::Mono,
                palette::TEXT,
            );
            list_head(ui, "Pilot service records");
            for pilot in &records.pilots {
                let active = view.crew.iter().any(|p| p.identity == Some(pilot.identity));
                para(
                    ui,
                    &format!(
                        "{} · {}",
                        pilot.name,
                        if active {
                            "CURRENT CREW"
                        } else {
                            "FORMER CREW"
                        }
                    ),
                    kit::size::BUTTON,
                    Face::Condensed,
                    palette::TEXT_TITLE,
                );
                let stats = &pilot.stats;
                para(
                    ui,
                    &format!(
                        "Missions {}   Kills {}   Ejections {}   Repairs {} C-bills",
                        stats.missions_flown, stats.kills, stats.ejections, stats.repairs_charged
                    ),
                    kit::size::LABEL,
                    Face::Mono,
                    palette::TEXT,
                );
                if stats.kill_reports < stats.missions_flown
                    || stats.ejection_reports < stats.missions_flown
                {
                    para(
                        ui,
                        "Some flight observations are unavailable.",
                        kit::size::LABEL,
                        Face::Body,
                        palette::TEXT_MUTED,
                    );
                }
                ui.add_space(6.0);
            }
        },
    );
}

// ---------------------------------------------------------- Co-op (host)

// **Board 3's co-op hosting** (lane wr10-touch8): the commander's CO-OP
// tab. Hosting: LANCE (a row a member, ASSIGN MECH on each player's, the
// ALLOWANCE stepper of the player chosen), REQUESTS (ADMIT / TURN AWAY,
// GRANT / IGNORE), CHAT (SAY, by the game's keyboard, and SEND); in the bar
// STOP (danger, asked once) and the status line. Not hosting (not drawn):
// what the tab is for, the password, the two listing switches and HOST
// CO-OP. Every press is an `Act` that `screens::touch_page` applies with
// the desktop page's own call on the client's co-op host (`coop_page.rs`,
// `crate::coop_host`).

use mercs_campaign::coop::{Allowance, PlayerKey};

/// The host's own state the page shows (`crate::coop_host::Host`'s).
#[derive(Clone, Debug, Default)]
pub(super) struct CoopHostState {
    pub(super) assigning: Option<PlayerKey>,
    pub(super) draft: String,
    pub(super) error: Option<String>,
    pub(super) listing: Option<String>,
    pub(super) password: String,
    pub(super) list_online: bool,
    pub(super) hide_locked: bool,
    /// The lobby is up (`Host::lobby`).
    pub(super) lobby: bool,
    /// Where the lobby will listen: the picker's label and the line saying
    /// where a friend joins (`crate::coop_host::Host::picker`).
    pub(super) picker: crate::coop_host::Picker,
    /// Where a friend joins the lobby that is up, never `0.0.0.0`
    /// (`crate::coop_host::Host::join_at`).
    pub(super) join_at: Vec<String>,
}

/// The words of SAY or the password after a key (context keys), for
/// [`Act::CoopDraft`] and [`Act::CoopPassword`].
pub(super) const COOP_DRAFT: &str = "touch-coop-draft";
pub(super) const COOP_PASSWORD: &str = "touch-coop-password";

/// The lance row whose ALLOWANCE the stepper shows (a context key).
const COOP_CHOSEN: &str = "touch-coop-chosen";

/// STOP is being asked (a context key, 1).
pub(super) const COOP_STOP: &str = "touch-coop-stop";

/// **The pad's B on STOP's ask** is KEEP HOSTING: answers whether it was
/// taken.
pub(super) fn coop_ask_back(context: &egui::Context) -> bool {
    let asking = context.data(|d| d.get_temp::<usize>(egui::Id::new(COOP_STOP))) == Some(1);
    if asking {
        context.data_mut(|d| d.remove::<usize>(egui::Id::new(COOP_STOP)));
        context.request_repaint();
    }
    asking
}

/// **A text field of the kit** at `rect` (`touch.field`): the box, its label
/// inside at the top, the words 16 body; a tap opens the game's keyboard on
/// it with `lines` above (the chat's), as the desktop's field. Answers the
/// words after a key, and whether Enter was pressed in it.
#[allow(clippy::too_many_arguments)]
fn coop_field(
    ui: &mut Ui,
    rect: egui::Rect,
    id: &str,
    label: &str,
    words: &str,
    hint: &str,
    secret: bool,
    lines: Vec<String>,
) -> (Option<String>, bool) {
    let painter = ui.painter().clone();
    let under = ui.painter().add(egui::Shape::Noop);
    let mut text = words.to_owned();
    let response = ui.put(
        rect,
        egui::TextEdit::singleline(&mut text)
            .id(egui::Id::new(id))
            .password(secret)
            .frame(false)
            .margin(egui::Margin {
                left: 12,
                right: 12,
                top: 16,
                bottom: 2,
            })
            .min_size(rect.size())
            .font(egui::FontId::new(
                kit::sizes().size(16.0, Face::Body),
                egui::FontFamily::Name("body-400".into()),
            ))
            .text_color(kit::colour(palette::TEXT))
            .hint_text(RichText::new(hint).color(kit::colour(palette::TEXT_MUTED)))
            .desired_width(rect.width())
            .vertical_align(Align::Center),
    );
    let response = ui::follow_focus(response);
    crate::osk::offer_with(ui.ctx(), &response, label, &text, secret, lines);
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let open = response.has_focus() || response.is_pointer_button_down_on();
    ui.painter().set(
        under,
        egui::Shape::rect_filled(rect, 0.0, kit::colour(palette::FIELD_BLACK)),
    );
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(
            1.0,
            kit::colour(if open {
                palette::AMBER
            } else {
                palette::STROKE_CONTROL
            }),
        ),
        egui::StrokeKind::Inside,
    );
    line(
        &painter,
        rect.min + egui::vec2(12.0, 4.0),
        &label.to_uppercase(),
        kit::size::LABEL,
        Face::CondensedLight,
        0.12,
        palette::AMBER_DIM,
        None,
    );
    (response.changed().then_some(text), entered)
}

/// **Co-op (host)** (board 3): see the section's head. STOP asks once first
/// (KEEP HOSTING safe, STOP danger; the desktop's acts at once). The pad
/// starts on the first ASSIGN MECH (or the first of the requests, then the
/// field); not hosting, on the password.
pub(super) fn coop(
    context: &egui::Context,
    page: Option<&mercs_coop::page::CommanderPage>,
    state: &CoopHostState,
    notice: &Option<String>,
) -> Option<Act> {
    let Some(page) = page else {
        return coop_not_hosting(context, state, notice);
    };
    let asking = context.data(|d| d.get_temp::<usize>(egui::Id::new(COOP_STOP))) == Some(1);
    if asking {
        let answer = ask_once(
            context,
            "Stop hosting",
            &[
                "Close the lobby? Every player joined is let go, and the lobby leaves the list.",
                "HOST CO-OP opens it again; the players join again.",
            ],
            ("KEEP HOSTING", Act::CoopKeep),
            ("STOP", Act::CoopStop),
            notice,
        );
        if answer.is_some() {
            context.data_mut(|d| d.remove::<usize>(egui::Id::new(COOP_STOP)));
        }
        return answer.filter(|a| *a != Act::CoopKeep);
    }
    let act = coop_hosting(context, page, state, notice);
    if act == Some(Act::CoopStop) {
        context.data_mut(|d| d.insert_temp(egui::Id::new(COOP_STOP), 1usize));
        context.request_repaint();
        return None;
    }
    act
}

/// The commander's CO-OP tab while not hosting: the desktop's words, the
/// password, LIST ON THE INTERNET, HIDE A LOCKED LOBBY (with a password and
/// listed), and HOST CO-OP with its refusal.
fn coop_not_hosting(
    context: &egui::Context,
    state: &CoopHostState,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    page(context, |ui, frame| {
        let painter = ui.painter().clone();
        let pane = frame.rect(
            kit::MARGIN,
            kit::PAGE_TOP,
            912.0,
            page_height(frame, kit::PAGE_TOP),
        );
        panel_box(&painter, pane, palette::PANEL_GLASS, Some(palette::AMBER));
        panel_title(&painter, pane, "Co-operative campaign");
        let words = "Host this career for up to three players. Each joins as a member of your crew, flies a Mech of your bay you assign them, and may refit it within the allowance you set. You choose the contract and launch; they fly your lance.";
        line(
            &painter,
            frame.at(36.0, 150.0),
            words,
            kit::size::BODY,
            Face::Body,
            0.0,
            palette::TEXT_BODY,
            Some(420.0),
        );
        // Where the lobby listens (ADR 0291): every address, or one of this
        // machine's; a press steps to the next. MERCS_COOP_BIND decides
        // alone when it is set.
        let picker = &state.picker;
        let listen = format!("LISTEN ON: {}", picker.label);
        if kit::button(
            ui,
            egui::Id::new("touch-coop-listen"),
            frame.rect(36.0, 256.0, 420.0, 48.0),
            &listen,
            Kind::Glass,
            !picker.lever,
        )
        .clicked()
        {
            act = Some(Act::CoopListen);
        }
        line(
            &painter,
            frame.at(36.0, 310.0),
            &picker.join,
            kit::size::LABEL,
            Face::Body,
            0.0,
            palette::TEXT_MUTED,
            Some(420.0),
        );
        let (password, _) = coop_field(
            ui,
            frame.rect(480.0, 152.0, 288.0, 48.0),
            "touch-coop-password",
            "Lobby password",
            &state.password,
            "none",
            true,
            Vec::new(),
        );
        if let Some(words) = password {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(COOP_PASSWORD), words));
            act = Some(Act::CoopPassword);
        }
        line(
            &painter,
            frame.at(776.0, 156.0),
            "Players type it to join; the mission's match asks the same.",
            kit::size::LABEL,
            Face::Body,
            0.0,
            palette::TEXT_MUTED,
            Some(148.0),
        );
        let listed = if state.list_online { "ON" } else { "OFF" };
        if kit::button(
            ui,
            egui::Id::new("touch-coop-list"),
            frame.rect(480.0, 216.0, 288.0, 48.0),
            &format!("LIST ON THE INTERNET: {listed}"),
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::CoopListOnline);
        }
        let mut notes = vec![
            "Listed: on the master server's list while the lobby forms (a lock marks a password); off it while a mission is flown.",
        ];
        if state.list_online && !state.password.is_empty() {
            let hidden = if state.hide_locked { "ON" } else { "OFF" };
            if kit::button(
                ui,
                egui::Id::new("touch-coop-hide"),
                frame.rect(480.0, 272.0 + frame.extra(), 288.0, 48.0),
                &format!("HIDE A LOCKED LOBBY: {hidden}"),
                Kind::Glass,
                true,
            )
            .clicked()
            {
                act = Some(Act::CoopHideLocked);
            }
            notes.push("Hidden: not listed at all; players join by the address you tell them.");
        }
        line(
            &painter,
            frame.at(776.0, 212.0),
            &notes.join("\n"),
            kit::size::LABEL,
            Face::Body,
            0.0,
            palette::TEXT_MUTED,
            Some(148.0),
        );
        let bar = kit::bottom_bar(ui, *frame, None);
        if let Some(why) = &state.error {
            line_mid(
                &painter.with_clip_rect(frame.bottom_rect(kit::MARGIN, 360.0, 720.0, 80.0)),
                frame.at(kit::MARGIN, 0.0).x,
                frame.bottom_rect(0.0, 396.0, 0.0, 0.0).top(),
                why,
                kit::size::BODY,
                Face::Body,
                0.0,
                palette::MONEY_NEG,
                false,
            );
        }
        if kit::button(
            ui,
            egui::Id::new("touch-coop-host"),
            bar.primary(176.0),
            "HOST CO-OP",
            Kind::Primary,
            true,
        )
        .clicked()
        {
            act = Some(Act::CoopHost);
        }
        start_here(ui, egui::Id::new("touch-coop-password"));
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

/// The tab while hosting, under STOP's ask.
fn coop_hosting(
    context: &egui::Context,
    page_view: &mercs_coop::page::CommanderPage,
    state: &CoopHostState,
    notice: &Option<String>,
) -> Option<Act> {
    use mercs_coop::page::{allowance_text, c_bills};
    let mut act = None;
    page(context, |ui, frame| {
        let painter = ui.painter().clone();
        let height = page_height(frame, kit::PAGE_TOP);
        let mut start = None;
        let mut first_request = None;
        kit::bottom_bar(ui, *frame, None);
        // The bar's middle: the chosen player's ALLOWANCE, or ASSIGN MECH's
        // CLOSE.
        let bar_cy = frame.bottom_rect(0.0, 396.0, 0.0, 0.0).top();
        let bar_label = |words: &str| {
            line_mid(
                &painter.with_clip_rect(frame.bottom_rect(584.0, 364.0, 144.0, 72.0)),
                frame.at(584.0, 0.0).x,
                bar_cy,
                words,
                kit::size::LABEL,
                Face::CondensedLight,
                0.12,
                palette::AMBER_DIM,
                false,
            );
        };
        // LANCE: a row a member (50, four on the panel), ASSIGN MECH on each
        // player's. ASSIGN MECH lists the bay in the rows' place.
        let lance = frame.rect(kit::MARGIN, kit::PAGE_TOP, 384.0, height);
        panel_box(&painter, lance, palette::PANEL_GLASS, Some(palette::AMBER));
        panel_title(&painter, lance, "Lance");
        let up = state.lobby;
        let players: Vec<usize> = page_view
            .lance
            .iter()
            .enumerate()
            .filter(|(_, row)| row.key.is_some())
            .map(|(i, _)| i)
            .collect();
        let chosen = ui
            .ctx()
            .data(|d| d.get_temp::<usize>(egui::Id::new(COOP_CHOSEN)))
            .filter(|i| players.contains(i))
            .or_else(|| players.first().copied());
        let rows = egui::Rect::from_min_max(
            frame.at(kit::MARGIN + 1.0, 146.0),
            egui::pos2(lance.right() - 1.0, lance.bottom() - 2.0),
        );
        let assigning = state
            .assigning
            .and_then(|key| page_view.lance.iter().find(|r| r.key == Some(key)));
        if let Some(row) = assigning.filter(|_| up) {
            let key = row.key.unwrap_or_default();
            scroll_region(ui, rows, "touch-coop-bay", |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for bay in &page_view.bay {
                    let taken = !bay.crewed_by.is_empty() && bay.crewed_by != row.row.name;
                    let text = if bay.crewed_by.is_empty() {
                        bay.designation.clone()
                    } else {
                        format!("{}  ({})", bay.designation, bay.crewed_by)
                    };
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), kit::ROW_ONE),
                        egui::Sense::hover(),
                    );
                    let id = egui::Id::new(("touch-coop-bay-row", bay.mech));
                    if kit::button(ui, id, rect, &text, Kind::Glass, !taken).clicked() {
                        act = Some(Act::CoopAssign(key, bay.mech));
                    }
                    if !taken {
                        start.get_or_insert(id);
                    }
                }
                if page_view.bay.is_empty() {
                    para(
                        ui,
                        "No Mechs in the bay.",
                        kit::size::BODY,
                        Face::Body,
                        palette::TEXT_MUTED,
                    );
                }
            });
            bar_label(&format!("A MECH FOR\n{}", row.row.name.to_uppercase()));
            let close = egui::Id::new("touch-coop-assign-close");
            if kit::button(
                ui,
                close,
                frame.bottom_rect(840.0, kit::BAR_BUTTON_TOP, 96.0, 48.0),
                "CLOSE",
                Kind::Glass,
                true,
            )
            .clicked()
            {
                act = Some(Act::CoopAssigning(None));
            }
            start.get_or_insert(close);
        } else {
            scroll_region(ui, rows, "touch-coop-lance", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (index, row) in page_view.lance.iter().enumerate() {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 50.0),
                        egui::Sense::hover(),
                    );
                    let r = &row.row;
                    let who = if r.commander {
                        format!("{} (you)", r.name)
                    } else if r.player {
                        r.name.clone()
                    } else {
                        format!("{} (AI)", r.name)
                    };
                    let mark = match (r.player, r.connected, r.ready) {
                        (false, ..) => "",
                        (true, false, _) => "OFFLINE",
                        (true, true, true) => "READY",
                        (true, true, false) => "NOT READY",
                    };
                    let mut sub = mercs_coop::page::mech_words(r);
                    if row.note == Some(mercs_coop::page::FREE_MECH_NOTE) {
                        sub.push_str(" · one stands free in the bay");
                    }
                    if r.commander {
                        sub.push_str(" · commander");
                    }
                    if row.spent > 0 {
                        sub.push_str(&format!(" · spent {}", c_bills(row.spent)));
                    }
                    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                    painter.rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                        0.0,
                        egui::Color32::from_white_alpha(31),
                    );
                    let pick = egui::Rect::from_min_max(
                        rect.min,
                        egui::pos2(rect.right() - 152.0, rect.bottom()),
                    );
                    // A player's row (left of ASSIGN MECH) chooses whose
                    // ALLOWANCE the stepper shows.
                    if let Some(key) = row.key {
                        let id = egui::Id::new(("touch-coop-member", key));
                        let response =
                            ui::follow_focus(ui.interact(pick, id, egui::Sense::click()));
                        kit::ring_inside(ui.ctx(), id);
                        if Some(index) == chosen {
                            let amber = palette::AMBER;
                            painter.rect_filled(
                                pick,
                                0.0,
                                egui::Color32::from_rgba_unmultiplied(
                                    amber.r, amber.g, amber.b, 26,
                                ),
                            );
                            painter.rect_filled(
                                egui::Rect::from_min_size(pick.min, egui::vec2(3.0, pick.height())),
                                0.0,
                                kit::colour(amber),
                            );
                        }
                        if response.clicked() {
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(egui::Id::new(COOP_CHOSEN), index));
                        }
                    }
                    let text = painter.with_clip_rect(
                        pick.shrink2(egui::vec2(12.0, 0.0))
                            .intersect(ui.clip_rect()),
                    );
                    let name = line(
                        &text,
                        egui::pos2(pick.left() + 12.0, rect.top() + 5.0),
                        &who,
                        kit::size::BUTTON,
                        Face::Condensed,
                        0.0,
                        palette::TEXT_TITLE,
                        None,
                    );
                    line(
                        &text,
                        egui::pos2(name.right() + 8.0, name.top() + 3.0),
                        mark,
                        kit::size::LABEL,
                        Face::CondensedLight,
                        0.12,
                        if r.ready {
                            palette::AMBER
                        } else {
                            palette::TEXT_MUTED
                        },
                        None,
                    );
                    line(
                        &text,
                        egui::pos2(pick.left() + 12.0, name.bottom() + 2.0),
                        &sub,
                        kit::size::LABEL,
                        Face::Mono,
                        0.0,
                        palette::TEXT_MUTED,
                        None,
                    );
                    if let Some(key) = row.key
                        && up
                    {
                        let id = egui::Id::new(("touch-coop-assign", key));
                        if kit::button(
                            ui,
                            id,
                            egui::Rect::from_min_max(
                                egui::pos2(rect.right() - 148.0, rect.top() + 1.0),
                                egui::pos2(rect.right() - 4.0, rect.bottom() - 1.0),
                            ),
                            "ASSIGN MECH",
                            Kind::Glass,
                            true,
                        )
                        .clicked()
                        {
                            act = Some(Act::CoopAssigning(Some(key)));
                        }
                        start.get_or_insert(id);
                    }
                }
            });
            // The chosen player's ALLOWANCE.
            if let Some(row) = chosen.and_then(|i| page_view.lance.get(i))
                && let Some(key) = row.key
                && up
            {
                let allowance = row.allowance.unwrap_or(Allowance::Limit(0));
                bar_label(&format!("ALLOWANCE\n{}", row.row.name.to_uppercase()));
                if let Some(by) = stepper_stop(
                    ui,
                    egui::Id::new("touch-coop-allowance"),
                    frame.at(936.0, 0.0).x,
                    bar_cy,
                    &allowance_text(allowance),
                    palette::AMBER,
                    allowance != Allowance::Limit(0),
                    allowance != Allowance::Unlimited,
                    (88.0, kit::GAP),
                ) {
                    act = Some(Act::CoopAllowance(key, by > 0));
                }
            }
        }
        // REQUESTS: who waits to join (ADMIT, TURN AWAY), what is asked
        // (GRANT, IGNORE), and the host's refusal.
        let requests = frame.rect(416.0, kit::PAGE_TOP, 248.0, height);
        panel_box(
            &painter,
            requests,
            palette::PANEL_GLASS,
            Some(palette::AMBER),
        );
        panel_title(&painter, requests, "Requests");
        let inside = egui::Rect::from_min_max(
            requests.min + egui::vec2(12.0, 44.0),
            requests.max - egui::vec2(4.0, 1.0),
        );
        scroll_region(ui, inside, "touch-coop-requests", |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if !up {
                return;
            }
            let pair = |ui: &mut Ui, ids: [egui::Id; 2], labels: [&str; 2]| {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 48.0),
                    egui::Sense::hover(),
                );
                let width = (rect.width() - kit::GAP - 8.0) * 0.5;
                let left = egui::Rect::from_min_size(rect.min, egui::vec2(width, 48.0));
                let right = left.translate(egui::vec2(width + kit::GAP, 0.0));
                [
                    kit::button(ui, ids[0], left, labels[0], Kind::Glass, true).clicked(),
                    kit::button(ui, ids[1], right, labels[1], Kind::Glass, true).clicked(),
                ]
            };
            for waiting in &page_view.waiting {
                para(
                    ui,
                    &format!("{} asks to join", waiting.name),
                    kit::size::BODY,
                    Face::Body,
                    palette::TEXT,
                );
                let ids = [
                    egui::Id::new(("touch-coop-admit", waiting.key)),
                    egui::Id::new(("touch-coop-turn-away", waiting.key)),
                ];
                let [admit, away] = pair(ui, ids, ["ADMIT", "TURN AWAY"]);
                if admit {
                    act = Some(Act::CoopAdmit(waiting.key));
                }
                if away {
                    act = Some(Act::CoopTurnAway(waiting.key));
                }
                first_request.get_or_insert(ids[0]);
                ui.add_space(6.0);
            }
            for request in &page_view.requests {
                para(
                    ui,
                    &format!("{} asks for the {}", request.name, request.designation),
                    kit::size::BODY,
                    Face::Body,
                    palette::TEXT,
                );
                let ids = [
                    egui::Id::new(("touch-coop-grant", request.key)),
                    egui::Id::new(("touch-coop-ignore", request.key)),
                ];
                let [grant, ignore] = pair(ui, ids, ["GRANT", "IGNORE"]);
                if grant {
                    act = Some(Act::CoopAssign(request.key, request.mech));
                }
                if ignore {
                    act = Some(Act::CoopIgnore(request.key));
                }
                first_request.get_or_insert(ids[0]);
                ui.add_space(6.0);
            }
            if page_view.waiting.is_empty() && page_view.requests.is_empty() {
                para(
                    ui,
                    "No one waits to join, and nothing is asked.",
                    kit::size::BODY,
                    Face::Body,
                    palette::TEXT_MUTED,
                );
            }
            if let Some(why) = &state.error {
                para(ui, why, kit::size::BODY, Face::Body, palette::MONEY_NEG);
            }
        });
        // CHAT: the lines, newest at the foot; SAY, and SEND under it.
        let chat = frame.rect(672.0, kit::PAGE_TOP, 264.0, height);
        panel_box(&painter, chat, palette::PANEL_GLASS, Some(palette::AMBER));
        panel_title(&painter, chat, "Chat");
        let lines_box = egui::Rect::from_min_max(
            chat.min + egui::vec2(12.0, 44.0),
            egui::pos2(chat.right() - 12.0, frame.at(0.0, 232.0 + frame.extra()).y),
        );
        let clip = painter.with_clip_rect(lines_box);
        let mut y = lines_box.bottom();
        let said: Vec<String> = page_view
            .chat
            .iter()
            .map(|(from, text)| format!("{from}: {text}"))
            .collect();
        if said.is_empty() {
            let galley = kit::text(
                &clip,
                "Nothing said yet.",
                kit::size::BODY,
                Face::Body,
                0.0,
                Some(lines_box.width()),
            );
            clip.galley(
                egui::pos2(lines_box.left(), y - galley.size().y),
                galley,
                kit::colour(palette::TEXT_MUTED),
            );
        }
        for words in said.iter().rev() {
            if y < lines_box.top() {
                break;
            }
            let galley = kit::text(
                &clip,
                words,
                kit::size::BODY,
                Face::Body,
                0.0,
                Some(lines_box.width()),
            );
            y -= galley.size().y + 4.0;
            clip.galley(
                egui::pos2(lines_box.left(), y),
                galley,
                kit::colour(palette::TEXT_BODY),
            );
        }
        // SAY over SEND (a field keeps Left and Right for its words, so the
        // pad reaches SEND by Down from it, not by Right).
        let say_top = 240.0 + frame.extra();
        let (draft, entered) = coop_field(
            ui,
            frame.rect(684.0, say_top, 240.0, 48.0),
            "touch-coop-say",
            "Say",
            &state.draft,
            "to the lance",
            false,
            said.clone(),
        );
        if let Some(words) = draft {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(COOP_DRAFT), words));
            act = Some(Act::CoopDraft);
        }
        let send = kit::button(
            ui,
            egui::Id::new("touch-coop-send"),
            frame.rect(804.0, say_top + 56.0, 120.0, 48.0),
            "SEND",
            Kind::Glass,
            up,
        )
        .clicked();
        if (send || entered) && up {
            act = Some(Act::CoopSay);
        }
        // The bar's left: STOP and the status line.
        if kit::button(
            ui,
            egui::Id::new("touch-coop-stop"),
            frame.bottom_rect(kit::MARGIN, kit::BAR_BUTTON_TOP, 120.0, 48.0),
            "STOP",
            Kind::Danger,
            true,
        )
        .clicked()
        {
            act = Some(Act::CoopStop);
        }
        let flying: Vec<_> = page_view.lance.iter().filter(|r| r.key.is_some()).collect();
        let ready = flying
            .iter()
            .filter(|r| r.row.connected && r.row.ready)
            .count();
        // Where a friend joins (ADR 0291), never the wildcard listened on.
        let address = match state.join_at.first() {
            Some(at) => at.clone(),
            None if page_view.address.ip().is_unspecified() => "EVERY ADDRESS".to_owned(),
            None => page_view.address.to_string(),
        };
        let status = if page_view.in_flight {
            format!("HOSTING · {address} · MISSION IN FLIGHT")
        } else if flying.is_empty() {
            format!("HOSTING · {address}")
        } else if page_view.all_ready {
            format!("HOSTING · {address} · ALL READY")
        } else {
            format!("HOSTING · {address} · {} OF {} READY", ready, flying.len())
        };
        let mut second = Vec::new();
        if state.join_at.len() > 1 {
            second.push(format!("also at {}", state.join_at[1..].join(", ")));
        }
        if let Some(contract) = &page_view.contract {
            second.push(format!("contract {contract}"));
        }
        if let Some(listing) = &state.listing {
            second.push(listing.clone());
        }
        second.push("Launch from the briefing, as in single player.".into());
        second.extend(page_view.aerotech.map(str::to_owned));
        let status_box = frame.bottom_rect(160.0, 364.0, 416.0, 72.0);
        let clip = painter.with_clip_rect(status_box);
        let head = line(
            &clip,
            status_box.min + egui::vec2(0.0, 8.0),
            &status,
            kit::size::LABEL,
            Face::CondensedLight,
            0.12,
            palette::AMBER,
            None,
        );
        line(
            &clip,
            egui::pos2(status_box.left(), head.bottom() + 4.0),
            &second.join(" · "),
            kit::size::BODY,
            Face::Body,
            0.0,
            palette::TEXT_BODY,
            Some(status_box.width()),
        );
        let start = start
            .or(first_request)
            .unwrap_or_else(|| egui::Id::new("touch-coop-say"));
        start_here(ui, start);
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}
