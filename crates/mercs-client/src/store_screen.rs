use super::*;
use mercs_shell::shell::{StockAction, StockFilter, StockLine, StockQuote, StoreView};
pub(crate) mod prop {
    include!("store_prop_screen.rs");
}

pub(super) fn region(context: &egui::Context, id: &str, rect: [f32; 4], add: impl FnOnce(&mut Ui)) {
    let scale = context.screen_rect().width() / 1920.0;
    egui::Area::new(egui::Id::new(id))
        .fade_in(false)
        .fixed_pos(egui::pos2(rect[0] * scale, rect[1]))
        .constrain(false)
        .sense(ui::POINTER_ONLY)
        .show(context, |ui| {
            ui.set_width(rect[2] * scale);
            ui.set_max_width(rect[2] * scale);
            ui.set_max_height(rect[3]);
            add(ui);
        });
}
fn stock_row(ui: &mut Ui, row: &StockLine, selected: bool, offered: bool) -> bool {
    let tint = match row.category {
        mercs_shell::shell::LabCategory::Energy => palette::ENERGY,
        mercs_shell::shell::LabCategory::Ballistic => palette::BALLISTIC,
        mercs_shell::shell::LabCategory::Missile => palette::MISSILE,
        mercs_shell::shell::LabCategory::Equipment => palette::EQUIPMENT,
    };
    row_pick(ui, selected, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            let (bar, _) = ui.allocate_exact_size(egui::vec2(4.0, 42.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, 0.0, colour(tint));
            ui.vertical(|ui| {
                label(
                    ui,
                    &type_ramp::LIST_TITLE,
                    palette::TEXT,
                    &format!("{}  × {}", row.label, row.quantity),
                );
                label(
                    ui,
                    &type_ramp::LIST_SUB,
                    if row.condition == "DAMAGED" {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT_MUTED
                    },
                    &format!("{} · {}", row.detail, row.condition),
                );
            });
            if offered {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    data(ui, &money(row.value));
                });
            }
        });
    })
}
fn quote(ui: &mut Ui, shell: &mut Shell, quote: &StockQuote, funds: i32) {
    let title = match quote.action {
        StockAction::Buy => "BUY ONE",
        StockAction::Sell => "SELL ONE",
        StockAction::Repair => "REPAIR ONE",
    };
    section_label(ui, title);
    label(
        ui,
        &type_ramp::BODY_SMALL,
        palette::TEXT_BODY,
        &quote.consequence,
    );
    ui.add_space(6.0);
    bay_detail::cash_summary(
        ui,
        if quote.delta > 0 { "CREDIT" } else { "CHARGE" },
        funds,
        quote.delta,
        quote.after,
    );
    ui.horizontal(|ui| {
        let clicked = if quote.action == StockAction::Buy {
            primary_enabled(ui, title, quote.refusal.is_none())
        } else {
            ui.add_enabled(
                quote.refusal.is_none(),
                egui::Button::new(title).min_size(egui::vec2(150.0, 36.0)),
            )
            .clicked()
        };
        if clicked {
            shell.transact_stock(quote.action, &quote.key);
        }
        muted(
            ui,
            &format!("Storage after: {} / 200", quote.capacity_after),
        );
    });
    if let Some(reason) = &quote.refusal {
        label(ui, &type_ramp::BODY_SMALL, palette::MONEY_NEG, reason);
    }
}
pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    view: &StoreView,
    notice: &Option<String>,
) {
    bottom_bar(context, shell, notice, |ui, shell| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass(ui, "OPEN MECHLAB") {
                shell.select_tab(mercs_shell::Tab::MechLab);
            }
        });
    });
    egui::CentralPanel::default().show(context, |_| {});
    region(context, "store-filters", [32.0, 96.0, 1856.0, 56.0], |ui| {
        ui.horizontal(|ui| {
            for filter in StockFilter::ALL {
                if ui
                    .selectable_label(view.filter == filter, filter.label())
                    .clicked()
                {
                    shell.filter_stock(view.query.clone(), filter);
                }
            }
            let mut query = view.query.clone();
            let search = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text("Search stock…")
                    .desired_width(270.0),
            );
            crate::osk::offer(ui.ctx(), &search, "Search stock", &query, false);
            if search.changed() {
                shell.filter_stock(query, view.filter);
            }
        });
    });
    if !view.read_only {
        region(
            context,
            "store-offered",
            [32.0, 168.0, 900.0, 808.0],
            |ui| {
                panel(ui, "Contract stock", |ui| {
                    muted(ui, "Buy one copy at a time. Prices are stored C-bills.");
                    ui.add_space(10.0);
                    prop::draw(ui, view.display);
                    egui::ScrollArea::vertical()
                        .id_salt("store-offered-list")
                        .max_height(208.0)
                        .min_scrolled_height(208.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for row in &view.offered {
                                ui.push_id(row.key.index, |ui| {
                                    if stock_row(
                                        ui,
                                        row,
                                        view.offered_selection.as_ref() == Some(&row.key),
                                        true,
                                    ) {
                                        shell.select_stock(true, row.key.clone());
                                    }
                                });
                                ui.add_space(4.0);
                            }
                            if view.offered.is_empty() {
                                body(ui, "No offered stock matches these filters.");
                            }
                        });
                    ui.add_space(14.0);
                    if let Some(q) = view.quotes.iter().find(|q| q.action == StockAction::Buy) {
                        quote(ui, shell, q, view.balance);
                    }
                    ui.add_space(10.0);
                    muted(ui, mercs_shell::shell::MARKET_NOTE);
                });
            },
        );
    }
    region(
        context,
        "store-owned",
        if view.read_only {
            [32.0, 168.0, 1856.0, 808.0]
        } else {
            [964.0, 168.0, 924.0, 808.0]
        },
        |ui| {
            panel(ui, "Owned inventory", |ui| {
                data(ui, &format!("{} / 200 storage slots", view.used));
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .id_salt("store-owned-list")
                    .max_height(290.0)
                    .min_scrolled_height(290.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for row in &view.owned {
                            ui.push_id(row.key.index, |ui| {
                                if stock_row(
                                    ui,
                                    row,
                                    view.owned_selection.as_ref() == Some(&row.key),
                                    false,
                                ) {
                                    shell.select_stock(false, row.key.clone());
                                }
                            });
                            ui.add_space(4.0);
                        }
                        if view.owned.is_empty() {
                            body(ui, "No owned stock matches these filters.");
                        }
                    });
                ui.add_space(10.0);
                for q in view.quotes.iter().filter(|q| q.action != StockAction::Buy) {
                    quote(ui, shell, q, view.balance);
                    ui.add_space(10.0);
                }
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    /// **Item 24, on the drawn store**: a row other than the first, picked
    /// and bought up to five times with the pointer on BUY ONE, is that many
    /// of that row. Before the fix the second press on bought the list's
    /// first row.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn buy_one_pressed_again_buys_the_picked_row_again() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let root = std::env::temp_dir().join(format!("mercs-item24-ui-{}", std::process::id()));
        let mut shell = Shell::new(SaveStore::new(root));
        super::super::super::prepare_store_review(&mut shell, &archive);
        shell.select_tab(mercs_shell::Tab::Store);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            let _ = context.run(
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
            );
        };
        for _ in 0..4 {
            frame(&mut shell, vec![]);
        }
        let before = shell.store_view();
        // The row with the most on offer that is not the list's first, and
        // presses that leave one of it: the last one moves the selection on,
        // which the shell's own tests hold.
        let (at, row) = before
            .offered
            .iter()
            .enumerate()
            .skip(1)
            .max_by_key(|(_, row)| row.quantity)
            .expect("a second row");
        let presses = (row.quantity - 1).min(5);
        assert!(
            presses >= 3,
            "{} has only {} on offer",
            row.label,
            row.quantity
        );
        let first = before.offered[0].clone();
        let owned = |shell: &Shell, item: &mercs_campaign::career::Item| {
            let mut bought = item.clone();
            bought.damaged = false;
            shell
                .career
                .as_ref()
                .unwrap()
                .inventory
                .iter()
                .filter(|i| **i == bought)
                .count()
        };
        let had = owned(&shell, &row.key.item);
        shell.select_stock(true, row.key.clone());
        let buy = egui::pos2(100.0, 875.0);
        for press in 1..=presses {
            frame(&mut shell, vec![egui::Event::PointerMoved(buy)]);
            for pressed in [true, false] {
                frame(
                    &mut shell,
                    vec![egui::Event::PointerButton {
                        pos: buy,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            frame(&mut shell, vec![]);
            let view = shell.store_view();
            assert_eq!(
                owned(&shell, &row.key.item),
                had + press,
                "press {press} bought row {at}, {}",
                row.label
            );
            assert_eq!(
                view.offered_selection.as_ref().map(|k| &k.item),
                Some(&row.key.item),
                "the row is still selected after press {press}"
            );
            assert_eq!(
                view.offered[0].quantity, first.quantity,
                "the first row, {}, is untouched",
                first.label
            );
        }
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            before.balance - presses as i32 * row.value
        );
    }
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn native_store_buttons_and_filters_reach_transactions_without_row_interception() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let root = std::env::temp_dir().join(format!("mercs-m5-ui-{}", std::process::id()));
        let mut shell = Shell::new(SaveStore::new(root));
        super::super::super::prepare_store_review(&mut shell, &archive);
        shell.select_tab(mercs_shell::Tab::Store);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            let _ = context.run(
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
            );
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
        for _ in 0..4 {
            frame(&mut shell, vec![]);
        }
        let before = shell.store_view();
        let quote = before
            .quotes
            .iter()
            .find(|q| q.action == StockAction::Buy)
            .unwrap();
        click(&mut shell, egui::pos2(100.0, 875.0));
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            quote.after,
            "BUY must receive the actual click"
        );
        let quote = shell
            .store_view()
            .quotes
            .into_iter()
            .find(|q| q.action == StockAction::Repair)
            .unwrap();
        click(&mut shell, egui::pos2(1060.0, 928.0));
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            quote.after,
            "REPAIR must receive the actual click"
        );
        assert!(
            !shell
                .career
                .as_ref()
                .unwrap()
                .inventory
                .iter()
                .any(|i| i.damaged)
        );
        let quote = shell
            .store_view()
            .quotes
            .into_iter()
            .find(|q| q.action == StockAction::Sell)
            .unwrap();
        click(&mut shell, egui::pos2(1060.0, 740.0));
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            quote.after,
            "SELL must receive the actual click"
        );
        click(&mut shell, egui::pos2(485.0, 114.0));
        click(&mut shell, egui::pos2(740.0, 114.0));
        frame(&mut shell, vec![egui::Event::Text("endo".into())]);
        frame(&mut shell, vec![]);
        let filtered = shell.store_view();
        assert_eq!(filtered.filter, StockFilter::Equipment);
        assert_eq!(filtered.offered.len(), 1);
        assert_eq!(filtered.offered[0].key.item.catalog_index, 8);
        let quote = filtered
            .quotes
            .iter()
            .find(|q| q.action == StockAction::Buy)
            .unwrap();
        click(&mut shell, egui::pos2(100.0, 875.0));
        assert_eq!(shell.career.as_ref().unwrap().balance, quote.after);
        assert!(
            shell
                .career
                .as_ref()
                .unwrap()
                .inventory
                .iter()
                .any(|i| i.class == mercs_campaign::career::ItemClass::Equipment
                    && i.catalog_index == 8)
        );
        click(&mut shell, egui::pos2(1825.0, 1040.0));
        assert_eq!(shell.screen, mercs_shell::Screen::MechLab);
    }
}
