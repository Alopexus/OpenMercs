use super::*;
use mercs_campaign::salvage::{HOLD_CAPACITY, TAKE_LIMIT};
use mercs_shell::shell::{SalvagePartLine, SalvageView};

/// The parts list's share of the page. The part and wreck column and the
/// company column split the rest.
const PARTS_SHARE: f32 = 0.44;
/// The TAKE button beside each part row.
const TAKE_WIDTH: f32 = 92.0;

/// A part's condition colour, as the repair bay colours a section.
fn tint(condition: &str) -> theme::Colour {
    match condition {
        "INTACT" => palette::MONEY_POS,
        "DAMAGED" => palette::AMBER,
        _ => palette::TEXT_MUTED,
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    archive: &Archive,
    view: SalvageView,
    notice: &Option<String>,
    effect: &mut Option<Effect>,
) {
    bottom_bar(context, shell, notice, |ui, shell| {
        if roster_screen::action(ui, "salvage-back", "BACK / DISCARD PICKS", true, false) {
            shell.cancel_salvage();
        }
        if glass(ui, "RESET PICKS") {
            shell.open_salvage(archive);
        }
        if roster_screen::action(ui, "salvage-accept", "ACCEPT SALVAGE", true, true) {
            let e = shell.accept_salvage();
            if !matches!(e, Effect::None) {
                *effect = Some(e);
            }
        }
    });
    egui::CentralPanel::default().show(context, |ui| {
        label(
            ui,
            &type_ramp::HEADLINE,
            palette::TEXT_TITLE,
            "SALVAGE RECOVERY",
        );
        muted(
            ui,
            &format!(
                "Working hangar {} / 12   Storage {} / {HOLD_CAPACITY}   No charge or direct credit",
                view.hangar_count, view.capacity
            ),
        );
        ui.add_space(8.0);
        filters(ui, shell, &view);
        ui.add_space(12.0);
        let height = ui.available_height();
        let gutter = theme::frame::GUTTER;
        let parts_width = (ui.available_width() * PARTS_SHARE).floor();
        let side = ((ui.available_width() - parts_width - 2.0 * gutter) / 2.0).floor();
        ui.horizontal_top(|ui| {
            column(ui, parts_width, height, |ui| parts(ui, shell, &view));
            ui.add_space(gutter);
            column(ui, side, height, |ui| {
                detail(ui, shell, &view);
                ui.add_space(gutter);
                wrecks(ui, shell, &view);
            });
            ui.add_space(gutter);
            let rest = ui.available_width();
            column(ui, rest, height, |ui| company(ui, shell, &view));
        });
    });
}

fn column(ui: &mut Ui, width: f32, height: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        Layout::top_down(Align::Min),
        |ui| {
            ui.set_width(width);
            add(ui);
        },
    );
}

/// ALL and the five part categories, each with what is left in it. A chip's
/// hover gives what this visit has taken against the category's limit.
fn filters(ui: &mut Ui, shell: &mut Shell, view: &SalvageView) {
    ui.horizontal(|ui| {
        if ui
            .selectable_label(view.filter.is_none(), format!("ALL  {}", view.available))
            .clicked()
        {
            shell.salvage_filter(None);
        }
        for line in &view.categories {
            let chip = ui
                .selectable_label(
                    view.filter == Some(line.category),
                    format!("{}  {}", line.category.label(), line.available),
                )
                .on_hover_text(format!("Taken this visit: {} / {TAKE_LIMIT}", line.taken));
            if chip.clicked() {
                shell.salvage_filter(Some(line.category));
            }
        }
    });
}

/// Every part the filter shows, from every wreck: pick a row for where it
/// came from, or TAKE it straight from the list.
fn parts(ui: &mut Ui, shell: &mut Shell, view: &SalvageView) {
    panel(ui, "Recoverable parts", |ui| {
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            muted(
                ui,
                &if view.parts.is_empty() {
                    "Nothing left to take here.".to_owned()
                } else {
                    format!(
                        "{}, from every wreck.",
                        count(view.parts.len(), "part", "parts")
                    )
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if roster_screen::action(
                    ui,
                    "salvage-take-all",
                    "TAKE ALL SHOWN",
                    !view.parts.is_empty(),
                    false,
                ) {
                    shell.take_all_salvage();
                }
            });
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt("salvage-parts")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                let mut heading = None;
                for (index, part) in view.parts.iter().enumerate() {
                    if view.filter.is_none() && heading != Some(part.category) {
                        if heading.is_some() {
                            ui.add_space(6.0);
                        }
                        section_label(ui, part.category.label());
                        heading = Some(part.category);
                    }
                    ui.push_id(("part", part.candidate, part.code), |ui| {
                        part_row(ui, shell, part, view.selected == Some(index));
                    });
                }
            });
    });
}

/// One part: a picking row, and its TAKE beside it rather than inside it,
/// since a picking row takes the clicks of anything it holds.
fn part_row(ui: &mut Ui, shell: &mut Shell, part: &SalvagePartLine, selected: bool) {
    ui.horizontal_top(|ui| {
        let width = (ui.available_width() - TAKE_WIDTH - ui.spacing().item_spacing.x).max(160.0);
        let picked = ui
            .allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                row_pick(ui, selected, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        label(ui, &type_ramp::LIST_TITLE, palette::TEXT_TITLE, &part.label);
                        muted(ui, &format!("{} · {}", part.wreck, part.sections));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            label(
                                ui,
                                &type_ramp::STATUS_BADGE,
                                tint(part.condition),
                                part.condition,
                            );
                        });
                    });
                })
            })
            .inner;
        if picked {
            shell.select_salvage_part(part.candidate, part.code);
        }
        // The row is a little taller than the button: sit it in the middle.
        ui.vertical(|ui| {
            ui.add_space(4.0);
            if roster_screen::action(
                ui,
                &format!("salvage-take-{}-{}", part.candidate, part.code),
                "TAKE",
                true,
                false,
            ) {
                shell.take_salvage(part.candidate, part.code);
            }
        });
    });
}

fn fact(ui: &mut Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        muted(ui, name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| body(ui, value));
    });
}

/// The selected part: where it comes from, what taking it costs the hold
/// and the category's limit, and how many the company already has.
fn detail(ui: &mut Ui, shell: &mut Shell, view: &SalvageView) {
    let part = view.selected.and_then(|i| view.parts.get(i));
    panel(
        ui,
        part.map_or("Selected part", |p| p.label.as_str()),
        |ui| {
            ui.set_min_width(ui.available_width());
            let Some(part) = part else {
                muted(ui, "Pick a part to see where it comes from.");
                return;
            };
            ui.horizontal(|ui| {
                label(
                    ui,
                    &type_ramp::STATUS_BADGE,
                    tint(part.condition),
                    part.condition,
                );
                label(
                    ui,
                    &type_ramp::STATUS_BADGE,
                    palette::TEXT_MUTED,
                    part.category.label(),
                );
            });
            ui.add_space(6.0);
            let wreck = view.wrecks.get(part.candidate);
            fact(
                ui,
                "From",
                &wreck.map_or_else(
                    || part.wreck.clone(),
                    |w| format!("{} · {} t", w.name, w.tonnage),
                ),
            );
            fact(
                ui,
                "Mounted in",
                &format!("{} · {}", part.sections, count(part.slots, "slot", "slots")),
            );
            fact(
                ui,
                "Hold space",
                &format!(
                    "{} · {} free",
                    count(part.hold.max(0) as usize, "slot", "slots"),
                    HOLD_CAPACITY - view.capacity
                ),
            );
            let taken = view
                .categories
                .iter()
                .find(|c| c.category == part.category)
                .map_or(0, |c| c.taken);
            fact(
                ui,
                "Taken this visit",
                &format!(
                    "{taken} / {TAKE_LIMIT} {}",
                    part.category.label().to_lowercase()
                ),
            );
            fact(
                ui,
                "In company stores",
                &format!("{} intact · {} damaged", view.held[0], view.held[1]),
            );
            fact(ui, "Store value", &money(part.value));
            if wreck.is_some_and(|w| w.storable) {
                muted(ui, "Its wreck can also be stored whole.");
            }
            ui.add_space(8.0);
            if roster_screen::action(ui, "salvage-take-selected", "TAKE", true, true) {
                shell.take_salvage(part.candidate, part.code);
            }
        },
    );
}

/// The wrecks: what is left on each, what was destroyed, and STORE MECH on
/// any that can be recovered whole. The selected part's wreck is lit.
fn wrecks(ui: &mut Ui, shell: &mut Shell, view: &SalvageView) {
    let source = view
        .selected
        .and_then(|i| view.parts.get(i))
        .map(|p| p.candidate);
    panel(ui, "Wrecks", |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        egui::ScrollArea::vertical()
            .id_salt("salvage-wrecks")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                if view.wrecks.is_empty() {
                    muted(ui, "No wrecks remain.");
                }
                for (index, wreck) in view.wrecks.iter().enumerate() {
                    ui.push_id(("wreck", index), |ui| {
                        row(ui, source == Some(index), |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                label(ui, &type_ramp::LIST_TITLE, palette::TEXT_TITLE, &wreck.name);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !wreck.storable {
                                        label(
                                            ui,
                                            &type_ramp::STATUS_BADGE,
                                            palette::TEXT_MUTED,
                                            "PARTS ONLY",
                                        );
                                    } else if roster_screen::action(
                                        ui,
                                        &format!("salvage-store-{index}"),
                                        "STORE MECH",
                                        true,
                                        false,
                                    ) {
                                        shell.select_salvage(index);
                                        shell.store_salvage();
                                    }
                                });
                            });
                            let mut line = format!(
                                "{} t · {} left",
                                wreck.tonnage,
                                count(wreck.parts, "part", "parts")
                            );
                            if !wreck.lost.is_empty() {
                                line += &format!(" · {} destroyed", wreck.lost.join(", "));
                            }
                            muted(ui, &line);
                        });
                    });
                }
            });
    });
}

/// A list row with its name and one button on the right.
fn company_row(ui: &mut Ui, name: &str, button: impl FnOnce(&mut Ui)) {
    row(ui, false, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            body(ui, name);
            ui.with_layout(Layout::right_to_left(Align::Center), button);
        });
    });
}

/// The company's side: its Mechs, its stores and what has been left behind.
/// The stores and the discards follow the filter.
fn company(ui: &mut Ui, shell: &mut Shell, view: &SalvageView) {
    panel(ui, "Company", |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        let height = ui.available_height();
        section_label(ui, &format!("Mechs · {} / 12", view.hangar_count));
        egui::ScrollArea::vertical()
            .id_salt("salvage-mechs")
            .max_height(height * 0.32)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (index, name) in &view.mechs {
                    ui.push_id(("mech", index), |ui| {
                        company_row(ui, name, |ui| {
                            if danger(ui, "LEAVE MECH") {
                                shell.leave_salvage_mech(*index);
                            }
                        });
                    });
                }
            });
        ui.add_space(8.0);
        section_label(ui, &format!("Stores · {} shown", view.inventory.len()));
        egui::ScrollArea::vertical()
            .id_salt("salvage-owned")
            .max_height(height * 0.36)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (index, name) in &view.inventory {
                    ui.push_id(("owned", index), |ui| {
                        company_row(ui, name, |ui| {
                            if roster_screen::action(
                                ui,
                                &format!("salvage-leave-item-{index}"),
                                "LEAVE ITEM",
                                true,
                                false,
                            ) {
                                shell.leave_salvage_item(*index);
                            }
                        });
                    });
                }
            });
        ui.add_space(8.0);
        section_label(ui, "Left behind");
        egui::ScrollArea::vertical()
            .id_salt("salvage-discard")
            .max_height(height * 0.10)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                if view.discarded.is_empty() {
                    muted(ui, "Nothing.");
                }
                for (index, name) in &view.discarded {
                    ui.push_id(("discard", index), |ui| {
                        company_row(ui, name, |ui| {
                            if roster_screen::action(
                                ui,
                                &format!("salvage-return-{index}"),
                                "TAKE BACK",
                                true,
                                false,
                            ) {
                                shell.return_salvage_item(*index);
                            }
                        });
                    });
                }
            });
        ui.add_space(8.0);
        muted(
            ui,
            "Leaving prefers a damaged duplicate; taking back prefers an intact one. Accept keeps the picks and leaves the rest behind.",
        );
    });
}
