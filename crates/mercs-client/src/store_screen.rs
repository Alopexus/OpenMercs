use super::*;
use mercs_shell::shell::{
    STOCK_MANY, StockAction, StockFilter, StockKey, StockLine, StockQuote, StockRun, StoreView,
};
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
/// Whether the selected row of a list stands elsewhere than when it was
/// last drawn: a repaired copy joined its intact row, a last one went, a
/// filter changed. The list then scrolls to it, the least that shows it.
pub(super) fn selection_moved(context: &egui::Context, list: &str, at: usize) -> bool {
    let id = egui::Id::new(("store-selection-at", list));
    context.data_mut(|data| {
        let before = data.get_temp::<usize>(id);
        data.insert_temp(id, at);
        before.is_some_and(|before| before != at)
    })
}
/// **A row's condition**, and in the owned list, which shows no price, what
/// a copy is worth where another row reads the same but for that.
pub(super) fn condition_words(row: &StockLine, offered: bool) -> String {
    if row.worth_tells && !offered {
        format!(
            "{} · worth {}",
            row.condition,
            mercs_campaign::debrief::grouped(row.value)
        )
    } else {
        row.condition.to_owned()
    }
}
fn stock_row(ui: &mut Ui, row: &StockLine, selected: bool, offered: bool) -> egui::Response {
    let tint = match row.category {
        mercs_shell::shell::LabCategory::Energy => palette::ENERGY,
        mercs_shell::shell::LabCategory::Ballistic => palette::BALLISTIC,
        mercs_shell::shell::LabCategory::Missile => palette::MISSILE,
        mercs_shell::shell::LabCategory::Equipment => palette::EQUIPMENT,
    };
    pick_response(ui, selected, |ui| {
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
                    &format!("{} · {}", row.detail, condition_words(row, offered)),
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
    // BUY FIVE beside BUY ONE, SELL FIVE beside SELL ONE: up to five of
    // the row, as many as can be had (`transact_stock_up_to`).
    let five = match quote.action {
        StockAction::Buy => Some("BUY FIVE"),
        StockAction::Sell => Some("SELL FIVE"),
        StockAction::Repair => None,
    };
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
        if let Some(five) = five
            && ui::follow_focus(ui.add_enabled(
                quote.refusal.is_none(),
                egui::Button::new(five).min_size(egui::vec2(150.0, 36.0)),
            ))
            .clicked()
        {
            shell.transact_stock_up_to(quote.action, &quote.key, STOCK_MANY);
        }
        if five.is_none() {
            muted(
                ui,
                &format!("Storage after: {} / 200", quote.capacity_after),
            );
        }
    });
    // With two buttons the line goes under them, and says what FIVE takes.
    if let Some(five) = five {
        let mut words = format!("Storage after: {} / 200", quote.capacity_after);
        if quote.refusal.is_none() {
            words += &format!(" · {five}: {} for {}", quote.many, money(quote.many_delta));
        }
        muted(ui, &words);
    }
    if let Some(reason) = &quote.refusal {
        label(ui, &type_ramp::BODY_SMALL, palette::MONEY_NEG, reason);
    }
}
/// **The selected item's details** (`StockLine::facts`, the shell's
/// weapon table): each name and its figure, `across` of them a line;
/// nothing for equipment.
fn details(ui: &mut Ui, id: &str, line: Option<&StockLine>, across: usize) {
    let Some(line) = line.filter(|line| !line.facts.is_empty()) else {
        return;
    };
    section_label(ui, "Details");
    egui::Grid::new(id)
        .num_columns(2 * across)
        .spacing([16.0, 2.0])
        .min_row_height(18.0)
        .show(ui, |ui| {
            for facts in line.facts.chunks(across) {
                for (name, figure) in facts {
                    label(ui, &type_ramp::BODY_SMALL, palette::TEXT_MUTED, name);
                    label(ui, &type_ramp::BODY_SMALL, palette::TEXT, figure);
                }
                ui.end_row();
            }
        });
}
/// What `ui` has drawn since its cursor stood at `top`, across its width:
/// a group of controls' place, for [`ui::pad_panel`].
pub(super) fn below(ui: &Ui, top: f32) -> egui::Rect {
    egui::Rect::from_x_y_ranges(
        ui.max_rect().x_range(),
        top..=ui.min_rect().bottom().max(top),
    )
}
/// The line a selection stands on.
fn chosen<'a>(lines: &'a [StockLine], key: &Option<StockKey>) -> Option<&'a StockLine> {
    let key = key.as_ref()?;
    lines.iter().find(|line| line.key == *key)
}
pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    view: &StoreView,
    notice: &Option<String>,
) {
    // The button at the right end takes the bar's whole width, so the notice
    // is laid out in what it leaves: after it, the bar drew it off screen.
    bottom_bar(context, shell, &None, |ui, shell| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass(ui, "OPEN MECHLAB") {
                shell.select_tab(mercs_shell::Tab::MechLab);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                notice_line(ui, notice);
            });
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
                    muted(
                        ui,
                        "Buy one copy at a time, or five. Prices are stored C-bills.",
                    );
                    ui.add_space(10.0);
                    prop::draw(ui, view.display);
                    // **The pad's panels** (LT and RT): this list, the BUY
                    // quote under it, the owned list, the SELL and REPAIR
                    // quotes; each comes back to its last row.
                    let list = egui::ScrollArea::vertical()
                        .id_salt("store-offered-list")
                        .max_height(208.0)
                        .min_scrolled_height(208.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (at, row) in view.offered.iter().enumerate() {
                                let shown = ui.push_id(row.key.index, |ui| {
                                    let selected =
                                        view.offered_selection.as_ref() == Some(&row.key);
                                    let pick = stock_row(ui, row, selected, true);
                                    note_row(&pick, true, &row.key, selected);
                                    if pick.clicked() {
                                        shell.select_stock(true, row.key.clone());
                                    }
                                });
                                if view.offered_selection.as_ref() == Some(&row.key)
                                    && selection_moved(ui.ctx(), "offered", at)
                                {
                                    shown.response.scroll_to_me(None);
                                }
                                ui.add_space(4.0);
                            }
                            if view.offered.is_empty() {
                                body(ui, "No offered stock matches these filters.");
                            }
                        });
                    ui::pad_panel(ui, "store-offered-list", list.inner_rect);
                    ui.add_space(14.0);
                    // The quote and, beside it, the selection's details.
                    let top = ui.cursor().top();
                    ui.columns(2, |columns| {
                        if let Some(q) = view.quotes.iter().find(|q| q.action == StockAction::Buy) {
                            quote(&mut columns[0], shell, q, view.balance);
                        }
                        details(
                            &mut columns[1],
                            "store-offered-details",
                            chosen(&view.offered, &view.offered_selection),
                            1,
                        );
                        columns[1].add_space(6.0);
                        muted(&mut columns[1], mercs_shell::shell::MARKET_NOTE);
                    });
                    ui::pad_panel(ui, "store-offered-quote", below(ui, top));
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
                let list = egui::ScrollArea::vertical()
                    .id_salt("store-owned-list")
                    .max_height(290.0)
                    .min_scrolled_height(290.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (at, row) in view.owned.iter().enumerate() {
                            let shown = ui.push_id(row.key.index, |ui| {
                                let selected = view.owned_selection.as_ref() == Some(&row.key);
                                let pick = stock_row(ui, row, selected, false);
                                note_row(&pick, false, &row.key, selected);
                                if pick.clicked() {
                                    shell.select_stock(false, row.key.clone());
                                }
                            });
                            if view.owned_selection.as_ref() == Some(&row.key)
                                && selection_moved(ui.ctx(), "owned", at)
                            {
                                shown.response.scroll_to_me(None);
                            }
                            ui.add_space(4.0);
                        }
                        if view.owned.is_empty() {
                            body(ui, "No owned stock matches these filters.");
                        }
                    });
                ui::pad_panel(ui, "store-owned-list", list.inner_rect);
                ui.add_space(10.0);
                // SELL and REPAIR side by side with the selection's details
                // under them, all above the bottom bar; the details alone
                // where nothing is sold.
                let quotes = view.quotes.iter().filter(|q| q.action != StockAction::Buy);
                if !view.read_only {
                    let top = ui.cursor().top();
                    ui.columns(2, |columns| {
                        for (q, column) in quotes.zip(columns) {
                            quote(column, shell, q, view.balance);
                        }
                    });
                    ui::pad_panel(ui, "store-owned-quotes", below(ui, top));
                    ui.add_space(10.0);
                }
                let owned = chosen(&view.owned, &view.owned_selection);
                details(ui, "store-owned-details", owned, 2);
            });
        },
    );
    quantity_window(context, shell, view);
}

// ------------------------------------------------- The pad's quantity window

/// **The pad's quantity window** (the owner's proposal for a controller):
/// A on a market row opens it to buy that row's item, A on an owned row to
/// sell it; the D-pad steps the quantity (Up and Down by one, Right and
/// Left by five), held between one and what the row, the funds and the
/// storage allow (`Shell::stock_run`); A takes that many through BUY
/// FIVE's call (`transact_stock_up_to`), B or a press outside it puts it
/// away, and the ring goes back to the row. The pad alone opens it: a
/// click, a finger and Enter on a row pick it as before, and the four
/// buttons stay as they are.
const QUANTITY: &str = "store-quantity";
/// Where the window stands while it is up.
const QUANTITY_RECT: &str = "store-quantity-window";
/// The store's rows this pass, for A to find ([`note_row`]).
const QUANTITY_ROWS: &str = "store-quantity-rows";
/// The list the ring goes back to once the window is put away (`true` the
/// market's), and the pass that put it away.
const QUANTITY_RETURN: &str = "store-quantity-return";
/// The most the window asks of a row, a bound no store reaches.
const QUANTITY_MOST: usize = 999;

/// The window's state while it is up.
#[derive(Clone, Debug)]
struct Quantity {
    buy: bool,
    item: mercs_campaign::career::Item,
    /// The row's control it was opened from.
    row: egui::Id,
    count: usize,
    /// The last step was a step down at one.
    least: bool,
}

/// A store row as this pass drew it.
#[derive(Clone, Debug)]
struct StoreRow {
    id: egui::Id,
    buy: bool,
    key: StockKey,
    rect: egui::Rect,
}

/// **A store row drawn** (`response`, its control; `buy`, a market row),
/// for the pad's A to open the window on. The selected row of the list a
/// window was just put away from takes the ring back, brought into view.
pub(super) fn note_row(response: &egui::Response, buy: bool, key: &StockKey, selected: bool) {
    let context = &response.ctx;
    let pass = context.cumulative_pass_nr();
    let back = context.data_mut(|d| {
        let rows = d.get_temp_mut_or_default::<(u64, Vec<StoreRow>)>(egui::Id::new(QUANTITY_ROWS));
        if rows.0 != pass {
            *rows = (pass, Vec::new());
        }
        rows.1.push(StoreRow {
            id: response.id,
            buy,
            key: key.clone(),
            rect: response.interact_rect,
        });
        let back = egui::Id::new(QUANTITY_RETURN);
        match d.get_temp::<(bool, u64)>(back) {
            Some((list, put)) if selected && list == buy && put + 2 >= pass => {
                d.remove::<(bool, u64)>(back);
                true
            }
            Some((_, put)) if put + 2 < pass => {
                d.remove::<(bool, u64)>(back);
                false
            }
            _ => false,
        }
    });
    if back {
        response.request_focus();
        response.scroll_to_me(None);
    }
}

/// The rows the last pass (or this one) drew.
fn rows_drawn(context: &egui::Context) -> Vec<StoreRow> {
    let pass = context.cumulative_pass_nr();
    context
        .data(|d| d.get_temp::<(u64, Vec<StoreRow>)>(egui::Id::new(QUANTITY_ROWS)))
        .filter(|(drawn, _)| drawn + 1 >= pass)
        .map(|(_, rows)| rows)
        .unwrap_or_default()
}

/// Puts the window away, the ring owed to the row's list.
fn close_quantity(context: &egui::Context, buy: bool) {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        d.remove::<Quantity>(egui::Id::new(QUANTITY));
        d.remove::<egui::Rect>(egui::Id::new(QUANTITY_RECT));
        d.insert_temp(egui::Id::new(QUANTITY_RETURN), (buy, pass));
    });
    context.request_repaint();
}

/// The line of the window's item and the run of it as things stand.
fn quantity_run(shell: &Shell, view: &StoreView, open: &Quantity) -> (Option<StockLine>, StockRun) {
    let (lines, action) = if open.buy {
        (&view.offered, StockAction::Buy)
    } else {
        (&view.owned, StockAction::Sell)
    };
    let line = lines.iter().find(|l| l.key.is_row_of(&open.item)).cloned();
    let run = line.as_ref().map_or_else(StockRun::default, |line| {
        shell.stock_run(action, &line.key, QUANTITY_MOST)
    });
    (line, run)
}

/// **The pad's step to the store's quantity window** (`route_pad_steps`,
/// before B's chain): with it up every step is its own (Up and Down a
/// step of one, Right and Left of five, A the purchase or sale, B away,
/// the rest nothing) and the step is taken. With it down, A on a store row
/// opens it on one and goes on to press the row, which picks it as before.
pub(crate) fn quantity_step(
    context: &egui::Context,
    shell: &mut Shell,
    step: crate::pad_bindings::MenuNav,
) -> bool {
    use crate::pad_bindings::MenuNav;
    let key = egui::Id::new(QUANTITY);
    let Some(mut open) = context.data(|d| d.get_temp::<Quantity>(key)) else {
        if step != MenuNav::Accept || shell.screen != mercs_shell::Screen::Store {
            return false;
        }
        let focused = context.memory(egui::Memory::focused);
        if let Some(row) = rows_drawn(context)
            .into_iter()
            .find(|r| Some(r.id) == focused)
        {
            shell.select_stock(row.buy, row.key.clone());
            context.data_mut(|d| {
                d.remove::<(bool, u64)>(egui::Id::new(QUANTITY_RETURN));
                d.insert_temp(
                    key,
                    Quantity {
                        buy: row.buy,
                        item: row.key.item,
                        row: row.id,
                        count: 1,
                        least: false,
                    },
                );
            });
            context.request_repaint();
        }
        return false;
    };
    if shell.screen != mercs_shell::Screen::Store {
        context.data_mut(|d| d.remove::<Quantity>(key));
        return false;
    }
    let view = shell.store_view();
    let (line, run) = quantity_run(shell, &view, &open);
    let most = run.totals.len();
    match step {
        MenuNav::Up | MenuNav::Down | MenuNav::Left | MenuNav::Right => {
            let by: i64 = match step {
                MenuNav::Up => 1,
                MenuNav::Down => -1,
                MenuNav::Right => 5,
                _ => -5,
            };
            let count = open.count.clamp(1, most.max(1));
            open.least = by < 0 && count == 1;
            open.count = (count as i64 + by).clamp(1, most.max(1) as i64) as usize;
            context.data_mut(|d| d.insert_temp(key, open));
        }
        MenuNav::Accept => {
            if let Some(line) = line
                && most > 0
            {
                let action = if open.buy {
                    StockAction::Buy
                } else {
                    StockAction::Sell
                };
                shell.transact_stock_up_to(action, &line.key, open.count.clamp(1, most));
            }
            close_quantity(context, open.buy);
        }
        MenuNav::Back => close_quantity(context, open.buy),
        _ => {}
    }
    context.request_repaint();
    true
}

/// **The quantity window, drawn** over the store on either frame, beside
/// the row it was opened from (the other half of the desktop's screen; on
/// the touch frame over the quote, right of the list), the row left lit in
/// the dimmed screen: the item, the quantity and its bounds, the price
/// each, the funds, the total and the balance after, and its two actions,
/// CANCEL and the commit (`BUY 3`), or BACK alone with the reason nothing
/// can be had. It holds the pad, and its commit (or BACK) takes the ring.
pub(super) fn quantity_window(context: &egui::Context, shell: &mut Shell, view: &StoreView) {
    let Some(mut open) = context.data(|d| d.get_temp::<Quantity>(egui::Id::new(QUANTITY))) else {
        return;
    };
    let (line, run) = quantity_run(shell, view, &open);
    let most = run.totals.len();
    open.count = open.count.clamp(1, most.max(1));
    let total = run.totals.get(open.count - 1).copied().unwrap_or(0);
    let action = if open.buy {
        StockAction::Buy
    } else {
        StockAction::Sell
    };
    // The price of one: the quote's, which a window with nothing to have
    // shows too.
    let each = view
        .quotes
        .iter()
        .find(|q| q.action == action)
        .map_or_else(|| run.totals.first().copied().unwrap_or(0), |q| q.delta);
    let why = (most == 0).then(|| {
        view.quotes
            .iter()
            .find(|q| q.action == action)
            .and_then(|q| q.refusal.clone())
            .or_else(|| {
                shell
                    .service_refusal(mercs_campaign::deployment::Service::EquipmentMarket)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "This record is no longer available.".to_owned())
    });
    let bound = if most == 0 {
        None
    } else if open.least {
        Some("One is the least.")
    } else if open.count == most {
        Some(match run.stop {
            Some(mercs_shell::shell::StockStop::Gone) if open.buy => {
                "That is all the market holds."
            }
            Some(mercs_shell::shell::StockStop::Gone) => "That is every one you own.",
            Some(mercs_shell::shell::StockStop::Funds) => "Your funds allow no more.",
            Some(mercs_shell::shell::StockStop::Storage) => "Storage allows no more.",
            _ => "No more can be had.",
        })
    } else {
        None
    };
    let row = rows_drawn(context)
        .into_iter()
        .find(|r| r.id == open.row)
        .map(|r| r.rect)
        .filter(|r| r.is_positive());
    let shown = QuantityShown {
        verb: if open.buy { "BUY" } else { "SELL" },
        label: line.as_ref().map_or_else(String::new, |l| l.label.clone()),
        held: line.as_ref().map_or(0, |l| l.quantity),
        count: open.count,
        most,
        each,
        total,
        balance: view.balance,
        bound,
        why,
    };
    let screen = context.screen_rect();
    let mut answer = None;
    egui::Area::new(egui::Id::new("store-quantity-area"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(context, |ui| {
            ui.set_clip_rect(screen);
            // The scrim takes every press outside the window: a cancel.
            if ui
                .interact(screen, ui.id().with("scrim"), egui::Sense::click())
                .clicked()
            {
                answer = Some(false);
            }
            scrim(ui.painter(), screen, row);
            let (rect, commit, cancel) = if crate::ui::touch::kit::fitted(ui.ctx()) {
                quantity_touch(ui, &shown, &mut answer)
            } else {
                quantity_desktop(ui, &shown, row, &mut answer)
            };
            let focused = ui.ctx().memory(egui::Memory::focused);
            let primary = commit.unwrap_or(cancel);
            if focused != Some(primary) && focused != Some(cancel) {
                ui.ctx().memory_mut(|m| m.request_focus(primary));
            }
            // The ring on the window's own stop, over the window (the
            // shell's ring is painted under this layer).
            if let Some(stop) = focused.filter(|f| *f == primary || *f == cancel)
                && let Some(drawn) = ui.ctx().read_response(stop)
            {
                crate::ui::touch::kit::ring(
                    ui.painter(),
                    drawn.interact_rect,
                    crate::ui::touch::kit::Ring::Outside,
                );
            }
            // **A and B on the window's two actions** (ADR 0303), drawn by
            // the window over itself: A commits (with nothing to have, A
            // puts the window away as BACK does), B cancels.
            {
                use crate::pad::PadButton;
                let rect_of = |id: egui::Id| ui.ctx().read_response(id).map(|r| r.rect);
                if let Some(at) = commit.and_then(rect_of) {
                    crate::pad_badges::badge(ui.painter(), at, PadButton::South);
                }
                if let Some(at) = rect_of(cancel) {
                    let on: &[PadButton] = if commit.is_some() {
                        &[PadButton::East]
                    } else {
                        &[PadButton::South, PadButton::East]
                    };
                    crate::pad_badges::badges(ui.painter(), at, on);
                }
            }
            let mut stops = vec![cancel];
            stops.extend(commit);
            ui::hold_pad(ui.ctx(), ui::PadHold::Stops(stops));
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(QUANTITY_RECT), rect));
        });
    context.data_mut(|d| d.insert_temp(egui::Id::new(QUANTITY), open.clone()));
    match answer {
        Some(true) => {
            if let Some(line) = &line
                && most > 0
            {
                shell.transact_stock_up_to(action, &line.key, open.count);
            }
            close_quantity(context, open.buy);
        }
        Some(false) => close_quantity(context, open.buy),
        None => {}
    }
}

/// What the window shows.
struct QuantityShown {
    verb: &'static str,
    label: String,
    /// How many the row holds.
    held: usize,
    count: usize,
    most: usize,
    /// The balance's change for one, and for the quantity.
    each: i32,
    total: i32,
    balance: i32,
    bound: Option<&'static str>,
    /// Why nothing can be had.
    why: Option<String>,
}

impl QuantityShown {
    fn held_line(&self) -> String {
        let (held, each) = if self.verb == "BUY" {
            ("on offer", "each")
        } else {
            ("owned", "credit each")
        };
        format!(
            "{} {held} \u{00b7} {} {each}",
            self.held,
            money(self.each.abs())
        )
    }

    fn middle(&self) -> &'static str {
        if self.verb == "BUY" {
            "CHARGE"
        } else {
            "CREDIT"
        }
    }

    fn commit(&self) -> String {
        format!("{} {}", self.verb, self.count)
    }
}

/// The screen dimmed but for the row the window was opened from, which an
/// amber line rings.
fn scrim(painter: &egui::Painter, screen: egui::Rect, row: Option<egui::Rect>) {
    let dim = Color32::from_black_alpha(153);
    let Some(row) = row.map(|r| r.intersect(screen)) else {
        painter.rect_filled(screen, 0.0, dim);
        return;
    };
    for part in [
        egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, row.min.y)),
        egui::Rect::from_min_max(egui::pos2(screen.min.x, row.max.y), screen.max),
        egui::Rect::from_min_max(
            egui::pos2(screen.min.x, row.min.y),
            egui::pos2(row.min.x, row.max.y),
        ),
        egui::Rect::from_min_max(
            egui::pos2(row.max.x, row.min.y),
            egui::pos2(screen.max.x, row.max.y),
        ),
    ] {
        if part.is_positive() {
            painter.rect_filled(part, 0.0, dim);
        }
    }
    painter.rect_stroke(
        row,
        0.0,
        egui::Stroke::new(2.0, colour(palette::AMBER)),
        egui::StrokeKind::Inside,
    );
}

/// **The desktop's window**, in the other half of the screen from the row:
/// the window's rect, its commit's id (none when nothing can be had) and
/// CANCEL's (or BACK's).
fn quantity_desktop(
    ui: &mut Ui,
    shown: &QuantityShown,
    row: Option<egui::Rect>,
    answer: &mut Option<bool>,
) -> (egui::Rect, Option<egui::Id>, egui::Id) {
    let screen = ui.ctx().screen_rect();
    let half = screen.width() * 0.5;
    let width = 640.0_f32.min(half - 48.0);
    let right = row.is_none_or(|r| r.center().x < screen.center().x);
    let left = if right {
        screen.center().x + (half - width) * 0.5
    } else {
        screen.left() + (half - width) * 0.5
    };
    let at = egui::pos2(left, screen.center().y - 220.0);
    let painter = ui.painter().clone();
    let under = painter.add(egui::Shape::Noop);
    let mut commit = None;
    let mut cancel = egui::Id::NULL;
    let inner = ui.scope_builder(
        egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(at, egui::vec2(width, 600.0))),
        |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(32, 28))
                .show(ui, |ui| {
                    ui.set_width(width - 64.0);
                    label(ui, &type_ramp::COLUMN_HEADER, palette::AMBER, shown.verb);
                    label(
                        ui,
                        &type_ramp::PANEL_TITLE,
                        palette::TEXT_TITLE,
                        &shown.label,
                    );
                    label(
                        ui,
                        &type_ramp::DATA_SMALL,
                        palette::TEXT_MUTED,
                        &shown.held_line(),
                    );
                    ui.add_space(16.0);
                    if let Some(why) = &shown.why {
                        label(ui, &type_ramp::BODY, palette::MONEY_NEG, why);
                    } else {
                        label(
                            ui,
                            &type_ramp::COLUMN_HEADER,
                            palette::TEXT_MUTED,
                            "QUANTITY",
                        );
                        ui.horizontal(|ui| {
                            label(
                                ui,
                                &type_ramp::HEADLINE,
                                palette::AMBER_BRIGHT,
                                &shown.count.to_string(),
                            );
                            ui.add_space(12.0);
                            label(
                                ui,
                                &type_ramp::DATA,
                                palette::TEXT_MUTED,
                                &format!("of 1 to {}", shown.most),
                            );
                        });
                        label(
                            ui,
                            &type_ramp::BODY_SMALL,
                            palette::TEXT_MUTED,
                            "Up and Down: one more or less. Left and Right: five.",
                        );
                        label(
                            ui,
                            &type_ramp::BODY_SMALL,
                            palette::AMBER,
                            shown.bound.unwrap_or(" "),
                        );
                        ui.add_space(10.0);
                        bay_detail::cash_summary(
                            ui,
                            shown.middle(),
                            shown.balance,
                            shown.total,
                            shown.balance.wrapping_add(shown.total),
                        );
                    }
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        let words = if shown.why.is_some() {
                            "BACK"
                        } else {
                            "CANCEL"
                        };
                        let back = ui::follow_focus(
                            ui.add(
                                egui::Button::new(
                                    RichText::new(words)
                                        .font(ui::font_id(&type_ramp::BUTTON))
                                        .color(colour(palette::TEXT)),
                                )
                                .fill(colour(palette::ROW))
                                .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)))
                                .min_size(egui::vec2(180.0, theme::controls::PRIMARY_HEIGHT)),
                            ),
                        );
                        cancel = back.id;
                        if back.clicked() {
                            *answer = Some(false);
                        }
                        if shown.why.is_none() {
                            ui.add_space(12.0);
                            let take = ui::follow_focus(
                                ui.add(
                                    egui::Button::new(
                                        RichText::new(shown.commit())
                                            .font(ui::font_id(&type_ramp::BUTTON))
                                            .color(colour(palette::ON_AMBER)),
                                    )
                                    .fill(colour(palette::AMBER))
                                    .stroke(egui::Stroke::new(1.0, colour(palette::AMBER)))
                                    .min_size(egui::vec2(220.0, theme::controls::PRIMARY_HEIGHT)),
                                ),
                            );
                            commit = Some(take.id);
                            if take.clicked() {
                                *answer = Some(true);
                            }
                        }
                    });
                })
                .response
                .rect
        },
    );
    let rect = inner.inner;
    painter.set(under, egui::Shape::rect_filled(rect, 0.0, QUANTITY_FILL));
    quantity_edges(&painter, rect);
    (rect, commit, cancel)
}

/// The window's fill: the touch frame's question's near-black, opaque (the
/// store's quote under it showed through a glass one).
const QUANTITY_FILL: Color32 = Color32::from_rgb(6, 6, 8);

/// The window's stroke and its amber line on top, over its fill.
fn quantity_edges(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0)),
        0.0,
        colour(palette::AMBER),
    );
}

/// One line of the touch window's type at `at`, wrapped at `wrap`: its
/// bottom.
#[allow(clippy::too_many_arguments)]
fn touch_line(
    painter: &egui::Painter,
    at: egui::Pos2,
    words: &str,
    size: f32,
    face: crate::ui::touch::kit::Face,
    ink: theme::Colour,
    wrap: Option<f32>,
) -> f32 {
    let galley = crate::ui::touch::kit::text(painter, words, size, face, 0.0, wrap);
    let bottom = at.y + galley.size().y;
    painter.galley(at, galley, colour(ink));
    bottom
}

/// **The touch frame's window**, over the quote right of the list (board
/// 3's store: the list 264-640, the quote 648-936), down to the frame's
/// foot: as [`quantity_desktop`] answers.
fn quantity_touch(
    ui: &mut Ui,
    shown: &QuantityShown,
    answer: &mut Option<bool>,
) -> (egui::Rect, Option<egui::Id>, egui::Id) {
    use crate::ui::touch::kit::{self, Face, Kind};
    let frame = kit::Frame::of(ui.ctx());
    let rect = frame.rect(648.0, kit::PAGE_TOP, 296.0, 328.0 + frame.extra());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 0.0, QUANTITY_FILL);
    quantity_edges(&painter, rect);
    let (left, wide) = (rect.left() + 14.0, rect.width() - 28.0);
    let at = |y: f32| egui::pos2(left, y);
    let mut y = rect.top() + 12.0;
    y = touch_line(
        &painter,
        at(y),
        shown.verb,
        kit::size::LABEL,
        Face::CondensedLight,
        palette::AMBER,
        None,
    ) + 2.0;
    y = touch_line(
        &painter,
        at(y),
        &shown.label,
        kit::size::PANEL_TITLE,
        Face::Condensed,
        palette::TEXT_TITLE,
        Some(wide),
    ) + 2.0;
    y = touch_line(
        &painter,
        at(y),
        &shown.held_line(),
        kit::size::LABEL,
        Face::Mono,
        palette::TEXT_MUTED,
        Some(wide),
    ) + 10.0;
    if let Some(why) = &shown.why {
        touch_line(
            &painter,
            at(y),
            why,
            kit::size::BODY,
            Face::Body,
            palette::MONEY_NEG,
            Some(wide),
        );
    } else {
        y = touch_line(
            &painter,
            at(y),
            "QUANTITY",
            kit::size::LABEL,
            Face::CondensedLight,
            palette::TEXT_MUTED,
            None,
        );
        let count = kit::text(
            &painter,
            &shown.count.to_string(),
            30.0,
            Face::Mono,
            0.0,
            None,
        );
        let size = count.size();
        painter.galley(at(y), count, colour(palette::AMBER_BRIGHT));
        touch_line(
            &painter,
            egui::pos2(left + size.x + 10.0, y + size.y - 20.0),
            &format!("of 1 to {}", shown.most),
            kit::size::DATA,
            Face::Mono,
            palette::TEXT_MUTED,
            None,
        );
        y += size.y + 2.0;
        y = touch_line(
            &painter,
            at(y),
            "Up and Down: one. Left and Right: five.",
            kit::size::LABEL,
            Face::Body,
            palette::TEXT_MUTED,
            Some(wide),
        ) + 2.0;
        y = touch_line(
            &painter,
            at(y),
            shown.bound.unwrap_or(" "),
            kit::size::LABEL,
            Face::Body,
            palette::AMBER,
            Some(wide),
        ) + 8.0;
        let after = shown.balance.wrapping_add(shown.total);
        let ink = |value: i32| {
            colour(if value < 0 {
                palette::MONEY_NEG
            } else if value > 0 {
                palette::MONEY_POS
            } else {
                palette::TEXT
            })
        };
        // The readout stacked, a line each, its figures at the right: the
        // bar's three columns clip a balance of eight figures at this width.
        let readout = egui::Rect::from_min_size(at(y), egui::vec2(wide, 66.0));
        painter.rect_filled(readout, 0.0, Color32::from_black_alpha(204));
        painter.rect_stroke(
            readout,
            0.0,
            egui::Stroke::new(1.0, Color32::from_white_alpha(51)),
            egui::StrokeKind::Inside,
        );
        for (line, (name, figure, ink)) in [
            ("FUNDS", money(shown.balance), colour(palette::TEXT)),
            (shown.middle(), money(shown.total), ink(shown.total)),
            ("AFTER", money(after), colour(palette::TEXT)),
        ]
        .into_iter()
        .enumerate()
        {
            let middle = readout.top() + 13.0 + 20.0 * line as f32;
            let head = kit::text(
                &painter,
                name,
                kit::size::LABEL,
                Face::CondensedLight,
                0.14,
                None,
            );
            let head_at = egui::pos2(readout.left() + 10.0, middle - head.size().y * 0.5);
            painter.galley(head_at, head, colour(palette::AMBER_DIM));
            let value = kit::text(&painter, &figure, kit::size::DATA, Face::Mono, 0.0, None);
            let value_at = egui::pos2(
                readout.right() - 10.0 - value.size().x,
                middle - value.size().y * 0.5,
            );
            painter.galley(value_at, value, ink);
        }
    }
    let foot = rect.bottom() - 14.0;
    let back_words = if shown.why.is_some() {
        "BACK"
    } else {
        "CANCEL"
    };
    let back_width = 104.0;
    let cancel = egui::Id::new("store-quantity-cancel");
    if kit::button(
        ui,
        cancel,
        egui::Rect::from_min_size(
            egui::pos2(left, foot - kit::GLASS_HEIGHT),
            egui::vec2(back_width, kit::GLASS_HEIGHT),
        ),
        back_words,
        Kind::Glass,
        true,
    )
    .clicked()
    {
        *answer = Some(false);
    }
    let mut commit = None;
    if shown.why.is_none() {
        let id = egui::Id::new("store-quantity-commit");
        if kit::button(
            ui,
            id,
            egui::Rect::from_min_max(
                egui::pos2(left + back_width + kit::GAP, foot - kit::PRIMARY_HEIGHT),
                egui::pos2(left + wide, foot),
            ),
            &shown.commit(),
            Kind::Primary,
            true,
        )
        .clicked()
        {
            *answer = Some(true);
        }
        commit = Some(id);
    }
    (rect, commit, cancel)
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
        // The texts of the last frame, to find a commit by its words: its
        // button is the lowest of them, under its title.
        let drawn = std::cell::RefCell::new(Vec::new());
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
                    *drawn.borrow_mut() = super::super::super::store_screen_tests::texts(context);
                },
            );
        };
        let button = |label: &str| {
            drawn
                .borrow()
                .iter()
                .filter(|shown| shown.text == label)
                .map(|shown| shown.rect.center())
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap_or_else(|| panic!("{label} is drawn"))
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
        let at = button("BUY ONE");
        click(&mut shell, at);
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            quote.after,
            "BUY must receive the actual click"
        );
        // REPAIR mends the row picked (ADR 0336): the damaged one.
        let damaged = shell
            .store_view()
            .owned
            .into_iter()
            .find(|row| row.key.item.damaged)
            .expect("a damaged row");
        shell.select_stock(false, damaged.key);
        frame(&mut shell, vec![]);
        let quote = shell
            .store_view()
            .quotes
            .into_iter()
            .find(|q| q.action == StockAction::Repair)
            .unwrap();
        let at = button("REPAIR ONE");
        click(&mut shell, at);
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
        let at = button("SELL ONE");
        click(&mut shell, at);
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
        let at = button("BUY ONE");
        click(&mut shell, at);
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
