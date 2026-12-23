use super::*;
use mercs_campaign::salvage::{HOLD_CAPACITY, TAKE_LIMIT};
use mercs_shell::shell::{SalvageLeaveView, SalvagePartLine, SalvageView, SalvageWreckLine};

/// The parts list's share of the page. The part and wreck column and the
/// company column split the rest.
const PARTS_SHARE: f32 = 0.44;
/// The TAKE button beside each part row.
const TAKE_WIDTH: f32 = 92.0;

/// A part's condition colour: a damaged one's the red it has in every list.
fn tint(condition: &str) -> theme::Colour {
    match condition {
        "INTACT" => palette::MONEY_POS,
        "DAMAGED" => palette::MONEY_NEG,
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

/// What the confirmation's answer was, this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LeaveAnswer {
    Review,
    Leave,
}

/// The confirmation's own memory: that it has been drawn, and that the
/// press which opened it has been let go.
const LEAVE_ARMED: &str = "salvage-leave-armed";

/// **Leaving salvage, asked once** (item 20): what is kept, what stays on
/// the field, REVIEW SALVAGE (the safe answer, focused when the question
/// opens) and LEAVE REMAINING SALVAGE. The page behind it is drawn as it
/// was and takes no input, so the draft, the selection, the filter and each
/// list's scroll are where the player left them.
///
/// **The press that opened it is not an answer.** LEAVE is dark until a
/// frame has passed with no button, Enter or Space held, so the click or
/// the key that pressed ACCEPT cannot run on into it. Escape, and a click
/// outside the panel, answer REVIEW.
pub(super) fn leave_confirmation(
    context: &egui::Context,
    confirm: &SalvageLeaveView,
) -> Option<LeaveAnswer> {
    let armed_id = egui::Id::new(LEAVE_ARMED);
    let seen = context.data(|d| d.get_temp::<bool>(armed_id));
    let quiet = context.input(|i| {
        !i.pointer.any_down() && !i.key_down(egui::Key::Enter) && !i.key_down(egui::Key::Space)
    });
    let armed = seen == Some(true) || (seen.is_some() && quiet);
    context.data_mut(|d| d.insert_temp(armed_id, armed));
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::new("salvage-leave")).show(context, |ui| {
        ui.set_width(520.0);
        label(
            ui,
            &type_ramp::HEADLINE,
            palette::TEXT_TITLE,
            if confirm.everything {
                "LEAVE ALL SALVAGE?"
            } else {
                "LEAVE REMAINING SALVAGE?"
            },
        );
        ui.add_space(8.0);
        section_label(ui, "The company keeps");
        for line in &confirm.kept {
            body(ui, line);
        }
        ui.add_space(8.0);
        section_label(ui, "Left on the field");
        for line in &confirm.lost {
            label(ui, &type_ramp::BODY, palette::AMBER_BRIGHT, line);
        }
        ui.add_space(8.0);
        muted(ui, "What is left cannot be recovered after this.");
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let review = ui.add(
                egui::Button::new(
                    RichText::new("REVIEW SALVAGE")
                        .font(ui::font_id(&type_ramp::BUTTON))
                        .color(colour(palette::ON_AMBER)),
                )
                .fill(colour(palette::AMBER))
                .min_size(egui::vec2(0.0, theme::controls::PRIMARY_HEIGHT)),
            );
            if seen.is_none() {
                review.request_focus();
            }
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("salvage-review"), review.rect));
            if ui::follow_focus(review).clicked() {
                answer = Some(LeaveAnswer::Review);
            }
            ui.add_space(12.0);
            let ink = if armed {
                palette::MONEY_NEG
            } else {
                palette::TEXT_DISABLED
            };
            let leave = ui.add_enabled(
                armed,
                egui::Button::new(
                    RichText::new("LEAVE REMAINING SALVAGE")
                        .font(ui::font_id(&type_ramp::BUTTON_SMALL))
                        .color(colour(ink)),
                )
                .fill(colour(
                    palette::MONEY_NEG.with_alpha(theme::controls::DANGER_FILL),
                ))
                .stroke(egui::Stroke::new(
                    1.0,
                    colour(palette::MONEY_NEG.with_alpha(theme::controls::DANGER_STROKE)),
                ))
                .min_size(egui::vec2(0.0, theme::controls::PRIMARY_HEIGHT)),
            );
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("salvage-leave-rect"), leave.rect));
            if ui::follow_focus(leave).clicked() {
                answer = Some(LeaveAnswer::Leave);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(LeaveAnswer::Review);
    }
    if answer.is_some() {
        context.data_mut(|d| d.remove::<bool>(armed_id));
    } else if !armed {
        // Until the opening press is let go the next frame must look again.
        context.request_repaint();
    }
    answer
}

pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    archive: &Archive,
    view: SalvageView,
    notice: &Option<String>,
    effect: &mut Option<Effect>,
) {
    let asking = view.confirm.is_some();
    if !asking {
        context.data_mut(|d| d.remove::<bool>(egui::Id::new(LEAVE_ARMED)));
    }
    if let Some(confirm) = &view.confirm {
        match leave_confirmation(context, confirm) {
            Some(LeaveAnswer::Review) => {
                shell.review_salvage();
            }
            Some(LeaveAnswer::Leave) => {
                let e = shell.confirm_leaving_salvage();
                if !matches!(e, Effect::None) {
                    *effect = Some(e);
                }
            }
            None => {}
        }
    }
    bottom_bar(context, shell, notice, |ui, shell| {
        // The question is up: the page behind it takes no input.
        if asking {
            ui.disable();
        }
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
        if asking {
            ui.disable();
        }
        label(
            ui,
            &type_ramp::HEADLINE,
            palette::TEXT_TITLE,
            "SALVAGE RECOVERY",
        );
        muted(
            ui,
            &format!(
                "Working hangar {} / 12   Storage {} slots used   No charge or direct credit",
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
            if let Some(wreck) = wreck.filter(|w| w.storable) {
                muted(
                    ui,
                    if wreck.damaged > 0 {
                        "Its wreck can also be stored whole, its damaged parts still on it."
                    } else {
                        "Its wreck can also be stored whole."
                    },
                );
            }
            ui.add_space(8.0);
            if roster_screen::action(ui, "salvage-take-selected", "TAKE", true, true) {
                shell.take_salvage(part.candidate, part.code);
            }
        },
    );
}

/// A wreck's line: what is left on it, how many of those parts are damaged
/// (drawn in red), and the sections it lost.
pub(super) fn wreck_words(wreck: &SalvageWreckLine) -> [String; 3] {
    let left = format!(
        "{} t · {} left",
        wreck.tonnage,
        count(wreck.parts, "part", "parts")
    );
    let damaged = match wreck.damaged {
        0 => String::new(),
        damaged => format!(" · {damaged} damaged"),
    };
    let lost = if wreck.lost.is_empty() {
        String::new()
    } else {
        format!(" · {} destroyed", wreck.lost.join(", "))
    };
    [left, damaged, lost]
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
                            let words = wreck_words(wreck);
                            ui.label(damage_line(
                                words.each_ref().map(String::as_str),
                                &egui::TextFormat::simple(
                                    ui::font_id(&type_ramp::LIST_SUB),
                                    colour(palette::TEXT_MUTED),
                                ),
                            ));
                        });
                    });
                }
            });
    });
}

/// A list row with its name and one button on the right.
fn company_row(ui: &mut Ui, name: [&str; 3], button: impl FnOnce(&mut Ui)) {
    row(ui, false, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(damage_line(
                name,
                &egui::TextFormat::simple(
                    ui::font_id(&type_ramp::BODY),
                    colour(palette::TEXT),
                ),
            ));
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
                        company_row(ui, [name, "", ""], |ui| {
                            if danger(ui, "LEAVE MECH") {
                                shell.leave_salvage_mech(*index);
                            }
                        });
                    });
                }
            });
        ui.add_space(8.0);
        section_label(
            ui,
            &format!(
                "Stores · {} shown",
                view.inventory.iter().map(|l| l.quantity).sum::<usize>()
            ),
        );
        egui::ScrollArea::vertical()
            .id_salt("salvage-owned")
            .max_height(height * 0.36)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                // A row by its place, which it keeps while a copy is left.
                for (place, line) in view.inventory.iter().enumerate() {
                    ui.push_id(("owned", place), |ui| {
                        let words = line.title_words();
                        company_row(ui, words.each_ref().map(String::as_str), |ui| {
                            if roster_screen::action(
                                ui,
                                &format!("salvage-leave-item-{place}"),
                                "LEAVE ITEM",
                                true,
                                false,
                            ) {
                                shell.leave_salvage_item(line.index);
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
                for (place, line) in view.discarded.iter().enumerate() {
                    ui.push_id(("discard", place), |ui| {
                        let words = line.title_words();
                        company_row(ui, words.each_ref().map(String::as_str), |ui| {
                            if roster_screen::action(
                                ui,
                                &format!("salvage-return-{place}"),
                                "TAKE BACK",
                                true,
                                false,
                            ) {
                                shell.return_salvage_item(line.index);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn confirm() -> SalvageLeaveView {
        SalvageLeaveView {
            everything: false,
            kept: vec!["2 parts taken into stores".into()],
            lost: vec![
                "Atlas, a wreck that could be stored, with 4 parts on it".into(),
                "3 recoverable parts on Hulk".into(),
            ],
        }
    }

    fn frame(
        host: &mut crate::ui::UiHost,
        events: Vec<egui::Event>,
    ) -> (Option<LeaveAnswer>, egui::Rect, egui::Rect) {
        host.push_events(events);
        let view = confirm();
        let mut out = (None, egui::Rect::NOTHING, egui::Rect::NOTHING);
        host.run((1920, 1080), |context| {
            out.0 = leave_confirmation(context, &view);
            let rect = |id: &str| {
                context
                    .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(id)))
                    .unwrap_or(egui::Rect::NOTHING)
            };
            out.1 = rect("salvage-review");
            out.2 = rect("salvage-leave-rect");
        });
        out
    }

    fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// **The press that opened the question cannot answer it.** With the
    /// mouse button still down from ACCEPT (or Enter still held), LEAVE is
    /// dark and a press on it does nothing; once the press is let go, LEAVE
    /// answers, REVIEW answers, and Escape is REVIEW.
    #[test]
    fn the_opening_press_is_not_an_answer_and_review_is_the_safe_default() {
        // The pointer is down where LEAVE will be, from the frame before.
        // The panel sizes itself over its first frames: measure it settled.
        let mut host = crate::ui::UiHost::new();
        for _ in 0..3 {
            frame(&mut host, vec![]);
        }
        let (_, review, leave) = frame(&mut host, vec![]);
        assert!(
            review.is_positive() && leave.is_positive(),
            "{review:?} {leave:?}"
        );
        assert!(leave.left() > review.right(), "REVIEW comes first");
        let at = leave.center();

        let mut held = crate::ui::UiHost::new();
        held.push_events(vec![egui::Event::PointerMoved(at), button(at, true)]);
        held.run((1920, 1080), |_| {});
        // The question opens under the held button; the release lands on
        // LEAVE and is not taken.
        assert_eq!(frame(&mut held, vec![]).0, None);
        assert_eq!(frame(&mut held, vec![button(at, false)]).0, None);
        assert_eq!(frame(&mut held, vec![]).0, None);
        // Let go, it is live: a fresh press and release answers.
        assert_eq!(frame(&mut held, vec![button(at, true)]).0, None);
        assert_eq!(
            frame(&mut held, vec![button(at, false)]).0,
            Some(LeaveAnswer::Leave)
        );

        // Enter held from ACCEPT: the focused control is REVIEW, so even a
        // key that repeats can only go back.
        let mut keyed = crate::ui::UiHost::new();
        keyed.push_events(vec![key(egui::Key::Enter, true)]);
        keyed.run((1920, 1080), |_| {});
        assert_eq!(frame(&mut keyed, vec![]).0, None);
        assert_eq!(
            frame(&mut keyed, vec![key(egui::Key::Enter, false)]).0,
            None
        );
        frame(&mut keyed, vec![]);
        assert_eq!(
            frame(
                &mut keyed,
                vec![key(egui::Key::Enter, true), key(egui::Key::Enter, false)]
            )
            .0,
            Some(LeaveAnswer::Review),
            "the question opens with REVIEW focused"
        );

        // A click on REVIEW, and Escape.
        let mut host = crate::ui::UiHost::new();
        frame(&mut host, vec![]);
        frame(&mut host, vec![]);
        let at = review.center();
        frame(
            &mut host,
            vec![egui::Event::PointerMoved(at), button(at, true)],
        );
        assert_eq!(
            frame(&mut host, vec![button(at, false)]).0,
            Some(LeaveAnswer::Review)
        );
        let mut host = crate::ui::UiHost::new();
        frame(&mut host, vec![]);
        frame(&mut host, vec![]);
        assert_eq!(
            frame(
                &mut host,
                vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)]
            )
            .0,
            Some(LeaveAnswer::Review)
        );
    }
}
