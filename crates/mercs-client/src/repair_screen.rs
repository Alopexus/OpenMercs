use super::*;
use mercs_shell::shell::{
    BulkRepair, MechLine, RepairPart, RepairScope, RepairSection, RepairView, SectionCondition, SectionLine,
};

/// The bay's list column, the Hangar's width.
const LIST_WIDTH: f32 = 600.0;
/// The narrowest the repair order may be squeezed to before the model gives
/// up its width: enough for a section row's name, figures, state and price.
const ORDER_MIN: f32 = 600.0;

/// A one-press repair's price, or FREE where Mercenary mode charges nothing.
pub(super) fn price(view: &RepairView, charge: i32) -> String {
    if view.free {
        "FREE".into()
    } else {
        money(charge)
    }
}

/// What a one-press repair would take, under its button.
pub(super) fn quote_line(quote: &BulkRepair) -> String {
    let left = quote.short.len() + quote.refused.len();
    match (quote.repaired, left) {
        (0, 0) => "Nothing to repair.".into(),
        (0, _) => "Nothing can be repaired now.".into(),
        (1, 0) => "1 Mech.".into(),
        (n, 0) => format!("{n} Mechs."),
        (n, left) => format!("{n} Mechs · {left} not fully repaired."),
    }
}

/// The bay's one action: the queue when sections are ticked, the whole Mech
/// otherwise. Its label, whether it can be pressed, and what it charges.
pub(super) fn primary(view: &RepairView) -> (String, bool, i32) {
    if view.pending {
        (
            format!("REPAIR QUEUED SECTIONS · {}", price(view, view.charge)),
            view.refusal.is_none(),
            view.charge,
        )
    } else {
        (
            format!("REPAIR THIS MECH · {}", price(view, view.this_mech.charge)),
            view.this_mech.available(),
            view.this_mech.charge,
        )
    }
}

/// The Hangar's condition colours, so a row and the wireframe agree.
pub(super) fn tint(condition: SectionCondition) -> theme::Colour {
    match condition {
        SectionCondition::Intact => palette::MONEY_POS,
        SectionCondition::Damaged => palette::AMBER,
        SectionCondition::Critical => palette::DANGER,
        SectionCondition::Destroyed => palette::EQUIPMENT,
    }
}

pub(super) fn state(condition: SectionCondition) -> &'static str {
    match condition {
        SectionCondition::Intact => "INTACT",
        SectionCondition::Damaged => "DAMAGED",
        SectionCondition::Critical => "CRITICAL",
        SectionCondition::Destroyed => "DESTROYED",
    }
}

fn warnings(ui: &mut Ui, quote: &BulkRepair, most: usize) {
    for (name, why) in quote.short.iter().chain(&quote.refused).take(most) {
        label(
            ui,
            &type_ramp::BODY_SMALL,
            palette::MONEY_NEG,
            &format!("{name}: {why}"),
        );
    }
}

pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    archive: &Archive,
    view: &RepairView,
    notice: &Option<String>,
) {
    bottom_bar(context, shell, notice, |ui, shell| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (text, enabled, _) = primary(view);
            if primary_enabled(ui, &text, enabled) {
                if view.pending {
                    shell.commit_repairs(archive);
                } else {
                    shell.repair_scope(RepairScope::Selected, archive);
                }
            }
            if view.pending && glass(ui, "CLEAR QUEUE") {
                shell.abandon_repairs();
            }
        });
    });
    egui::CentralPanel::default().show(context, |ui| {
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(LIST_WIDTH, height),
                Layout::top_down(Align::Min),
                |ui| bay(ui, shell, archive, view),
            );
            ui.add_space(theme::frame::GUTTER);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), height),
                Layout::top_down(Align::Min),
                |ui| {
                    let mech = view.mechs.get(view.selected);
                    header(ui, mech);
                    ui.add_space(theme::frame::GUTTER);
                    let rest = ui.available_height();
                    ui.horizontal_top(|ui| {
                        let column = ui.available_width();
                        let side = theme::viewport::HANGAR_MIN
                            .min((column - ORDER_MIN - theme::frame::GUTTER).max(0.0));
                        if side > 0.0 {
                            let row = mech.map(|mech| HangarRow {
                                list: BayList::Owned,
                                index: view.selected,
                                mech: mech.clone(),
                                loadout: Default::default(),
                                price: 0,
                                affordable: true,
                            });
                            bay_detail::preview(ui, archive, row.as_ref(), egui::vec2(side, rest));
                            ui.add_space(theme::frame::GUTTER);
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), rest),
                            Layout::top_down(Align::Min),
                            |ui| order(ui, shell, view),
                        );
                    });
                },
            );
        });
    });
}

/// The list column: the company's one-press repairs over the Mechs, which
/// take whatever height is left, so a full hangar scrolls instead of running
/// off the page.
fn bay(ui: &mut Ui, shell: &mut Shell, archive: &Archive, view: &RepairView) {
    panel(ui, "Repair bay", |ui| {
        ui.set_min_height(ui.available_height());
        let damaged = view.mechs.iter().filter(|mech| mech.damaged).count();
        muted(
            ui,
            &match damaged {
                0 => format!("All {} Mechs are intact.", view.mechs.len()),
                1 => format!("1 of {} Mechs needs repair.", view.mechs.len()),
                n => format!("{n} of {} Mechs need repair.", view.mechs.len()),
            },
        );
        if view.free {
            body(ui, "Mercenary mode: repairs are free.");
        }
        ui.add_space(10.0);
        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        ui.horizontal_top(|ui| {
            for (title, scope, quote) in [
                ("REPAIR PILOTED", RepairScope::Piloted, &view.piloted),
                ("REPAIR ALL", RepairScope::All, &view.all),
            ] {
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        if glass_enabled_sized(
                            ui,
                            &format!("{title} · {}", price(view, quote.charge)),
                            quote.available(),
                            width,
                        ) {
                            shell.repair_scope(scope, archive);
                        }
                        muted(ui, &quote_line(quote));
                    },
                );
            }
        });
        ui.add_space(14.0);
        section_label(ui, "Mechs");
        egui::ScrollArea::vertical()
            .id_salt("repair-mechs")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                for (index, mech) in view.mechs.iter().enumerate() {
                    let quote = view.quotes.get(index);
                    if mech_row(ui, mech, quote, view.selected == index, view) {
                        shell.select_mech(index);
                    }
                    ui.add_space(6.0);
                }
            });
    });
}

/// One Mech in the list, and a picking row: the row is the control.
fn mech_row(
    ui: &mut Ui,
    mech: &MechLine,
    quote: Option<&BulkRepair>,
    selected: bool,
    view: &RepairView,
) -> bool {
    row_pick(ui, selected, |ui| {
        ui.horizontal(|ui| {
            label(
                ui,
                &type_ramp::LIST_TITLE,
                palette::TEXT_TITLE,
                &mech.display_name,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // The row's price is its button's: a section the company
                // has no stock for is left out, and the row says so.
                match quote {
                    Some(quote) if quote.available() => {
                        let short = if quote.short.is_empty() {
                            ""
                        } else {
                            " · PART MISSING"
                        };
                        label(
                            ui,
                            &type_ramp::STATUS_BADGE,
                            palette::MONEY_NEG,
                            &format!("REPAIR {}{short}", price(view, quote.charge)),
                        );
                    }
                    Some(quote) if !quote.refused.is_empty() => {
                        label(ui, &type_ramp::STATUS_BADGE, palette::MONEY_NEG, "CANNOT REPAIR");
                    }
                    _ if mech.damaged => {
                        label(ui, &type_ramp::STATUS_BADGE, palette::MONEY_NEG, "DAMAGED");
                    }
                    _ => {
                        label(ui, &type_ramp::STATUS_BADGE, palette::MONEY_POS, "INTACT");
                    }
                }
            });
        });
        muted(
            ui,
            &format!(
                "{} · {} t · {}",
                mech.designation,
                mech.tonnage,
                mech.pilot.as_deref().unwrap_or("no pilot")
            ),
        );
    })
}

/// What a part's row says after its name when the part is damaged.
pub(super) const fn part_damage(part: &RepairPart) -> &'static str {
    if part.damaged { " · Damaged" } else { "" }
}

/// The strip over the model and the order: which Mech, and who flies it.
fn header(ui: &mut Ui, mech: Option<&MechLine>) {
    let title = mech.map_or_else(|| "The bay".to_owned(), |m| m.display_name.clone());
    panel(ui, &title, |ui| {
        ui.set_min_width(ui.available_width());
        match mech {
            Some(mech) => muted(
                ui,
                &format!(
                    "{} · {} t · {}",
                    mech.designation,
                    mech.tonnage,
                    mech.pilot.as_deref().unwrap_or("no pilot")
                ),
            ),
            None => muted(ui, "Nothing is selected."),
        }
    });
}

/// The repair order: the Mech's condition, its sections with what each costs,
/// the parts the repair takes, and the funds after it.
fn order(ui: &mut Ui, shell: &mut Shell, view: &RepairView) {
    let mech = view.mechs.get(view.selected);
    panel(ui, "Repair order", |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        egui::ScrollArea::vertical()
            .id_salt("repair-order")
            .max_height((ui.available_height() - 116.0).max(120.0))
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                // The Hangar overview's density, so the eight sections and
                // their parts fit under the condition without scrolling.
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.spacing_mut().interact_size.y = 24.0;
                if let Some(mech) = mech {
                    section_label(ui, "Condition");
                    bay_detail::condition_overview(ui, &mech.sections);
                    ui.add_space(8.0);
                }
                section_label(ui, "Sections");
                muted(
                    ui,
                    "Tick to repair only some · front / rear / structure, now → full",
                );
                ui.add_space(6.0);
                for section in &view.sections {
                    let line = mech.and_then(|mech| mech.sections.get(section.index));
                    section_row(ui, shell, section, line, view);
                }
                ui.add_space(10.0);
                section_label(ui, "Replacement parts");
                if view.parts.is_empty() {
                    muted(ui, "None needed.");
                }
                for part in &view.parts {
                    ui.horizontal(|ui| {
                        let ink = if part.missing {
                            palette::MONEY_NEG
                        } else {
                            palette::TEXT
                        };
                        let after = format!(
                            " · {}{}",
                            part.section,
                            if part.missing { " · MISSING" } else { "" }
                        );
                        ui.label(damage_line(
                            [&part.label, part_damage(part), &after],
                            &egui::TextFormat::simple(
                                ui::font_id(&type_ramp::BODY_SMALL),
                                colour(ink),
                            ),
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            muted(
                                ui,
                                &format!("{} · {}", part.source, price(view, part.charge)),
                            );
                        });
                    });
                }
                if view.parts.iter().any(|part| part.missing) {
                    muted(
                        ui,
                        if view.deployed { "Sections short of stock receive armour and structure only. Deferred parts cost nothing now." } else { "A section short of stock is left by a one-press repair. Buy the part in the Store to repair it." },
                    );
                }
            });
        ui.add_space(8.0);
        let (_, _, charge) = primary(view);
        bay_detail::cash_summary(
            ui,
            "REPAIRS",
            view.balance,
            charge,
            view.balance.wrapping_sub(charge),
        );
        if view.pending {
            if let Some(reason) = &view.refusal {
                label(ui, &type_ramp::BODY_SMALL, palette::MONEY_NEG, reason);
            }
        } else {
            warnings(ui, &view.this_mech, 2);
        }
    });
}

/// One section: its tick, its figures, its state and what repairing it costs.
fn section_row(
    ui: &mut Ui,
    shell: &mut Shell,
    section: &RepairSection,
    line: Option<&SectionLine>,
    view: &RepairView,
) {
    let condition = line.map_or(SectionCondition::Intact, SectionLine::condition);
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(egui::vec2(4.0, 22.0), egui::Sense::hover());
        ui.painter().rect_filled(bar, 0.0, colour(tint(condition)));
        let mut checked = section.selected;
        let response = ui.allocate_ui_with_layout(
            egui::vec2(150.0, 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(150.0);
                ui.add_enabled(
                    section.damaged || checked,
                    egui::Checkbox::new(&mut checked, section.name),
                )
            },
        );
        if response.inner.changed() {
            shell.queue_repair_section(section.index, checked);
        }
        label(
            ui,
            &type_ramp::DATA_SMALL,
            if section.damaged {
                palette::TEXT
            } else {
                palette::TEXT_MUTED
            },
            &format!(
                "{} / {} / {} → {} / {} / {}",
                section.current[0],
                section.current[1],
                section.current[2],
                section.target[0],
                section.target[1],
                section.target[2]
            ),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if section.damaged {
                label(
                    ui,
                    &type_ramp::DATA_SMALL,
                    if section.short_of_stock {
                        palette::MONEY_NEG
                    } else {
                        palette::AMBER
                    },
                    &if section.short_of_stock && !view.deployed {
                        "NO STOCK".to_owned()
                    } else {
                        price(view, section.charge)
                    },
                );
            }
            label(
                ui,
                &type_ramp::STATUS_BADGE,
                tint(condition),
                state(condition),
            );
        });
    });
    ui.add_space(1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn native_repair_queue_clear_and_commit_are_atomic() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let root = std::env::temp_dir().join(format!("mercs-m5-repair-ui-{}", std::process::id()));
        let mut shell = Shell::new(SaveStore::new(root));
        super::super::super::prepare_store_review(&mut shell, &archive);
        shell.select_tab(mercs_shell::Tab::Repair);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::draw(context, shell, &archive, &mut None, &mut None);
                },
            )
        };
        // **Where a label was painted**, so a control is pressed by its text
        // and not by a coordinate that the next layout change moves.
        fn painted(shapes: &[egui::epaint::Shape], prefix: &str) -> Option<egui::Pos2> {
            shapes.iter().find_map(|shape| match shape {
                egui::epaint::Shape::Vec(inner) => painted(inner, prefix),
                egui::epaint::Shape::Text(text) if text.galley.text().starts_with(prefix) => {
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                _ => None,
            })
        }
        let find = |shell: &mut Shell, prefix: &str| {
            let shapes: Vec<_> = frame(shell, vec![])
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            painted(&shapes, prefix).unwrap_or_else(|| panic!("no {prefix:?} is drawn"))
        };
        let click = |shell: &mut Shell, pos: egui::Pos2| {
            frame(shell, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    shell,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            frame(shell, vec![]);
        };
        let press = |shell: &mut Shell, prefix: &str| {
            let at = find(shell, prefix);
            click(shell, at);
        };
        for _ in 0..4 {
            frame(&mut shell, vec![]);
        }
        for label in ["REPAIR PILOTED", "REPAIR ALL", "REPAIR THIS MECH"] {
            find(&mut shell, label);
        }

        // **By hand**: tick the arm, clear the queue, and nothing has changed.
        let before = shell.career.clone();
        press(&mut shell, "Left arm");
        assert!(shell.repair_view(&archive).pending);
        assert_eq!(shell.career, before);
        press(&mut shell, "CLEAR QUEUE");
        assert!(!shell.repair_view(&archive).pending);
        assert_eq!(shell.career, before);

        // Tick it again and repair the queue: the quote is what is charged,
        // and the stock it named is taken.
        press(&mut shell, "Left arm");
        let quote = shell.repair_view(&archive);
        assert!(quote.pending && quote.refusal.is_none());
        press(&mut shell, "REPAIR QUEUED SECTIONS");
        assert!(!shell.repair_view(&archive).pending);
        assert_eq!(shell.career.as_ref().unwrap().balance, quote.balance_after);
        assert_eq!(
            shell.career.as_ref().unwrap().inventory.len(),
            before.unwrap().inventory.len() - quote.stock_consumed
        );
        assert!(shell.career.as_ref().unwrap().hangar[0].config.pieces[4].internal > 0);

        // **One press**: the arm shot off again, then REPAIR THIS MECH, which
        // charges exactly what its button quoted.
        let mech = &mut shell.career.as_mut().unwrap().hangar[0];
        mech.config.pieces[4].armor = 0;
        mech.config.pieces[4].internal = 0;
        let quote = shell.repair_view(&archive).this_mech;
        assert_eq!(quote.repaired, 1, "{quote:?}");
        let balance = shell.career.as_ref().unwrap().balance;
        press(&mut shell, "REPAIR THIS MECH");
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            balance - quote.charge
        );
        assert!(!shell.repair_view(&archive).this_mech.available());
        assert!(!shell.repair_view(&archive).pending);
    }
}
