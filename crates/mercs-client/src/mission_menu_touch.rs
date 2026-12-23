//! **The pause menu on the touch frame** (lane touch-1; board 2's pause
//! menu and board 4's Options rows, `docs/design/touch-shell/`). The same
//! model ([`MissionMenu`]) as the desktop's; only the drawing differs, and
//! only while the host lays out on the fit frame (`ui::touch::kit::fitted`).
//!
//! - **The rows**: a 400-wide panel, PAUSED and the subtitle over 56-unit
//!   two-line rows (the label and its line, `row_note`), *Abort* and *Quit*
//!   24 below a divider in danger text. **A row is pressed, not hovered**
//!   (board 2, decision 7): the pointer never chooses by resting.
//! - **The question**: CANCEL above the destructive button (solid danger
//!   red), stacked, 356 x 56; the pad starts on CANCEL as today.
//! - **Options**: the whole frame. The tabs at y 16-64, the tab's rows
//!   (56 high, label left, value right) in a scroll a finger drags, the
//!   chosen row's explanation in a panel beside them, BACK in the bottom
//!   bar. No keyboard hints: the pad's are the board's (A, B).
//!
//! The rows keep the desktop's choices as cells at the kit's sizes; a
//! number, or more than four choices, is the kit's stepper
//! (`kit::stepper`), a track's figure in it and its explanation under the
//! label (no slider inside the rows' scroll).

use super::*;
use crate::ui::touch::kit::{self, Face, Frame, Kind, Ring, size};

/// The panel of the rows and the question: 400 wide at x 280, from y 16.
const PANEL: [f32; 3] = [280.0, 16.0, 400.0];
/// The panel's side padding and the rows' top inside it.
const PANEL_PAD: f32 = 20.0;
const ROWS_TOP: f32 = 68.0;
/// The gap and divider before the rows that end something.
const DANGER_BREAK: f32 = 24.0;
/// A row's height: 56, and what six leave each other of the frame.
fn row_height(rows: usize) -> f32 {
    let room = 440.0 - 2.0 * PANEL[1] - ROWS_TOP - DANGER_BREAK - PANEL_PAD;
    (room / rows as f32).clamp(kit::ROW_ONE, kit::ROW_TWO)
}
/// The question's buttons: 356 x 56, CANCEL at panel y 260, the
/// destructive one at 324.
const ASK_BUTTON: [f32; 2] = [356.0, 56.0];
const ASK_CANCEL_TOP: f32 = 260.0;
const ASK_TAKE_TOP: f32 = 324.0;
/// The question's height.
const ASK_HEIGHT: f32 = 400.0;

/// Options: the tab strip's top, the rows' column and the explanation's.
const TABS_TOP: f32 = 16.0;
const OPTION_ROWS: [f32; 3] = [24.0, 72.0, 568.0];
const EXPLAIN: [f32; 2] = [600.0, 336.0];
/// The rows' bottom on the 440 frame (the bottom bar's top less a gap).
pub(super) const ROWS_BOTTOM: f32 = 352.0;
/// A heading over the rows that wait for the next flight.
const HEADING: f32 = 24.0;
/// A choice's cell: 48 high, 96 wide for up to three, 82 for four, 64 for
/// more (board 4, decision 2); 8 apart.
const CELL_GAP: f32 = 8.0;

/// A tab's width on the strip (board 4: GRAPHICS 128, COCKPIT AND HUD 184,
/// SOUND 104, VR 72), and any other's by its letters.
fn tab_width(name: &str) -> f32 {
    match name {
        "GRAPHICS" => 128.0,
        "COCKPIT AND HUD" => 184.0,
        "SOUND" => 104.0,
        "VR" => 72.0,
        _ => 32.0 + 9.0 * name.len() as f32,
    }
}

/// A choice cell's width for a row of `n` choices.
fn cell_width(n: usize) -> f32 {
    match n {
        0..=3 => 96.0,
        4 => 82.0,
        _ => 64.0,
    }
}

/// White at a share of full.
fn white(alpha: f32) -> egui::Color32 {
    egui::Color32::from_white_alpha((alpha * 255.0).round() as u8)
}

/// Amber at a share of full.
fn amber(alpha: f32) -> egui::Color32 {
    let a = palette::AMBER;
    egui::Color32::from_rgba_unmultiplied(a.r, a.g, a.b, (alpha * 255.0).round() as u8)
}

/// **Paint the menu on the touch frame** (see the module's header).
pub(super) fn draw(
    context: &egui::Context,
    menu: MissionMenu,
    situation: Situation,
    subtitle: &str,
) -> Pointer {
    let mut pointer = Pointer::default();
    note_pad(context, menu);
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(context, |ui| {
            let frame = Frame::of(context);
            // The flight frozen behind, dimmed .62 (board 2).
            ui.painter()
                .rect_filled(frame.screen, 0.0, egui::Color32::from_black_alpha(158));
            pointer = if menu.page() == Page::Options {
                draw_options(ui, frame, menu, situation)
            } else {
                draw_list(ui, frame, menu, situation, subtitle)
            };
        });
    pointer
}

/// Where [`note_pad`] keeps the last choice, the last pass a finger (or
/// the mouse) was used, and whether the pad's choice shows.
const PAD_SEEN: &str = "mission-menu-touch-pad";

/// **The pad's choice shows once the pad or the keys are used** (the phone,
/// touch-1's run: the last-tapped row stayed tinted). A finger's press or
/// release hides the choice's tint; a key, or the choice moving with no
/// finger in the last two passes (a pad step), shows it again.
pub(super) fn note_pad(context: &egui::Context, menu: MissionMenu) {
    let id = egui::Id::new(PAD_SEEN);
    let now = (menu.page(), menu.tab, menu.chosen());
    let pass = context.cumulative_pass_nr();
    let last = context.data(|d| d.get_temp::<((Page, usize, usize), u64, bool)>(id));
    let pointer = context
        .input(|i| i.pointer.any_pressed() || i.pointer.any_released() || i.pointer.any_down());
    let keyed = context.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
    });
    let (touched, seen) = match last {
        _ if pointer => (pass, false),
        _ if keyed => (0, true),
        Some((chosen, touched, seen)) => {
            let stepped = chosen != now && pass > touched + 2;
            (touched, seen || stepped)
        }
        None => (0, false),
    };
    context.data_mut(|d| d.insert_temp(id, (now, touched, seen)));
}

/// Whether the pad's choice shows this pass ([`note_pad`]).
fn pad_seen(context: &egui::Context) -> bool {
    context
        .data(|d| d.get_temp::<((Page, usize, usize), u64, bool)>(egui::Id::new(PAD_SEEN)))
        .is_some_and(|(_, _, seen)| seen)
}

/// The pad's hint at the frame's bottom right: A and B in their circles.
fn pad_hints(painter: &egui::Painter, frame: Frame, back: &str) {
    let mut x = frame.at(704.0, 0.0).x;
    let y = frame.bottom_rect(0.0, 382.0, 0.0, 0.0).top();
    for (glyph, fill, words) in [
        ("A", egui::Color32::from_rgb(0x8F, 0xD1, 0x6A), "SELECT"),
        ("B", kit::colour(palette::MONEY_NEG), back),
    ] {
        let centre = egui::pos2(x + 10.0, y);
        painter.circle_filled(centre, 10.0, fill);
        let letter = kit::text(painter, glyph, 13.0, Face::Condensed, 0.0, None);
        painter.galley(centre - letter.size() * 0.5, letter, egui::Color32::BLACK);
        let label = kit::text(painter, words, size::CHIP, Face::CondensedLight, 0.1, None);
        let at = egui::pos2(x + 26.0, y - label.size().y * 0.5);
        x = at.x + label.size().x + 14.0;
        painter.galley(at, label, kit::colour(palette::TEXT_BODY));
    }
}

/// The rows, a question, or the wait, in the 400 panel.
fn draw_list(
    ui: &mut egui::Ui,
    frame: Frame,
    menu: MissionMenu,
    situation: Situation,
    subtitle: &str,
) -> Pointer {
    let mut pointer = Pointer::default();
    let painter = ui.painter().clone();
    let [px, py, pw] = PANEL;
    let rows = MissionMenu::rows(situation);
    let ending = |row: Row| matches!(row, Row::Abort | Row::Quit);
    let height = match menu.page() {
        Page::Rows => {
            let breaks = if rows.iter().any(|r| ending(*r)) {
                DANGER_BREAK
            } else {
                0.0
            };
            ROWS_TOP + rows.len() as f32 * row_height(rows.len()) + breaks + PANEL_PAD
        }
        Page::Confirm(_) => ASK_HEIGHT,
        _ => 200.0,
    };
    // Centred in any height a taller display adds.
    let panel = frame.rect(px, py + frame.extra() * 0.5, pw, height);
    painter.rect_filled(
        panel,
        0.0,
        egui::Color32::from_rgba_unmultiplied(6, 6, 8, 235),
    );
    painter.rect_stroke(
        panel,
        0.0,
        egui::Stroke::new(1.0, kit::colour(palette::STROKE_GLASS)),
        egui::StrokeKind::Inside,
    );
    let danger_page = matches!(menu.page(), Page::Confirm(_));
    painter.rect_filled(
        egui::Rect::from_min_size(
            panel.min,
            egui::vec2(pw, if danger_page { 3.0 } else { 2.0 }),
        ),
        0.0,
        kit::colour(if danger_page {
            palette::DANGER
        } else {
            palette::AMBER
        }),
    );
    let at = |x: f32, y: f32| panel.min + egui::vec2(x, y);
    let inner = pw - 2.0 * PANEL_PAD;

    match menu.page() {
        Page::Rows => {
            let title = kit::text(
                &painter,
                "PAUSED",
                size::PAGE_TITLE,
                Face::Condensed,
                0.06,
                None,
            );
            painter.galley(at(PANEL_PAD, 12.0), title, kit::colour(palette::TEXT_TITLE));
            let sub = kit::text(&painter, subtitle, size::BODY, Face::Body, 0.0, Some(inner));
            painter.galley(at(PANEL_PAD, 42.0), sub, kit::colour(palette::TEXT_MUTED));
            let mut y = ROWS_TOP;
            let mut broken = false;
            for (index, row) in rows.iter().enumerate() {
                if ending(*row) && !broken {
                    broken = true;
                    y += DANGER_BREAK;
                    painter.rect_filled(
                        egui::Rect::from_min_size(at(0.0, y - 1.0), egui::vec2(pw, 1.0)),
                        0.0,
                        white(0.20),
                    );
                }
                let rect = egui::Rect::from_min_size(
                    at(1.0, y),
                    egui::vec2(pw - 2.0, row_height(rows.len())),
                );
                y += row_height(rows.len());
                let response = ui.interact(
                    rect,
                    ui.id().with(("mission-menu", index)),
                    egui::Sense::click(),
                );
                if response.clicked() {
                    pointer.clicked = Some(Click::Item(index));
                }
                let chosen = index == menu.chosen() && pad_seen(ui.ctx());
                let fill = if response.is_pointer_button_down_on() {
                    white(0.14)
                } else if chosen {
                    amber(0.10)
                } else {
                    white(0.03)
                };
                painter.rect_filled(rect, 0.0, fill);
                painter.rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                    0.0,
                    white(0.10),
                );
                if chosen {
                    painter.rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                        0.0,
                        kit::colour(palette::AMBER),
                    );
                }
                let ink = if ending(*row) {
                    kit::colour(palette::MONEY_NEG)
                } else {
                    kit::colour(palette::TEXT)
                };
                let label = kit::text(
                    &painter,
                    &row_label(*row, situation).to_uppercase(),
                    size::PANEL_TITLE,
                    Face::Condensed,
                    0.04,
                    None,
                );
                let note = kit::text(
                    &painter,
                    row_note(*row, situation),
                    size::BODY,
                    Face::Body,
                    0.0,
                    None,
                );
                let block = label.size().y + 2.0 + note.size().y;
                let top = rect.center().y - block * 0.5;
                let note_top = top + label.size().y + 2.0;
                painter.galley(egui::pos2(rect.min.x + 19.0, top), label, ink);
                painter.galley(
                    egui::pos2(rect.min.x + 19.0, note_top),
                    note,
                    kit::colour(palette::TEXT_MUTED),
                );
            }
            pad_hints(&painter, frame, "RESUME");
        }
        Page::Confirm(row) => {
            let (title, body, take) = question(row, situation);
            let title = kit::text(
                &painter,
                title,
                size::PAGE_TITLE,
                Face::Condensed,
                0.04,
                Some(inner),
            );
            painter.galley(at(PANEL_PAD, 16.0), title, kit::colour(palette::TEXT_TITLE));
            let body = kit::text(&painter, body, 16.0, Face::Body, 0.0, Some(inner));
            painter.galley(at(PANEL_PAD, 56.0), body, kit::colour(palette::TEXT));
            let [w, h] = ASK_BUTTON;
            // Safe on top (board 2, decision 6); the model's items are the
            // destructive one (0) and CANCEL (1).
            for (item, top, label, kind) in [
                (CANCEL, ASK_CANCEL_TOP, "CANCEL".to_owned(), Kind::Glass),
                (0, ASK_TAKE_TOP, take.to_uppercase(), Kind::DangerSolid),
            ] {
                let rect = egui::Rect::from_min_size(at(PANEL_PAD, top), egui::vec2(w, h));
                let response = ui.interact(
                    rect,
                    ui.id().with(("mission-menu", item)),
                    egui::Sense::click(),
                );
                if response.clicked() {
                    pointer.clicked = Some(Click::Item(item));
                }
                let state = if response.is_pointer_button_down_on() {
                    kit::State::Pressed
                } else {
                    kit::State::Rest
                };
                // CANCEL is a glass button at the question's 56 height.
                kit::paint_button(&painter, rect, &label, kind, state);
                if item == menu.chosen() {
                    kit::ring(&painter, rect, Ring::Outside);
                }
            }
            pad_hints(&painter, frame, "CANCEL");
        }
        Page::Switching(side) => {
            let title = kit::text(
                &painter,
                "PLEASE WAIT",
                size::PAGE_TITLE,
                Face::Condensed,
                0.06,
                None,
            );
            painter.galley(at(PANEL_PAD, 16.0), title, kit::colour(palette::TEXT_TITLE));
            let body = format!(
                "Switching... the mission restarts from its beginning under {}.",
                side.word()
            );
            let body = kit::text(&painter, &body, 16.0, Face::Body, 0.0, Some(inner));
            painter.galley(at(PANEL_PAD, 56.0), body, kit::colour(palette::TEXT));
        }
        Page::Options | Page::Controls => {}
    }
    pointer
}

/// **The tabs along the frame's top**, the open one amber.
pub(super) fn tab_strip(
    ui: &egui::Ui,
    frame: Frame,
    names: &[&str],
    open: usize,
    menu: MissionMenu,
    pointer: &mut Pointer,
) {
    let painter = ui.painter().clone();
    // The tabs: the open one amber with its bottom corners cut.
    let mut x = kit::MARGIN;
    // A page of many tabs shares the frame's width.
    let count = names.len() as f32;
    let wide: f32 = names.iter().map(|name| tab_width(name)).sum();
    let room = 960.0 - 2.0 * kit::MARGIN - kit::GAP * (count - 1.0);
    let share = (room / wide).min(1.0);
    for (index, name) in names.iter().enumerate() {
        let w = tab_width(name) * share;
        let rect = frame.rect(x, TABS_TOP, w, kit::GLASS_HEIGHT);
        x += w + kit::GAP;
        let response = ui.interact(
            rect,
            ui.id().with(("mission-menu-tab", index)),
            egui::Sense::click(),
        );
        if response.clicked() {
            pointer.clicked = Some(Click::Tab(index));
        }
        let selected = index == open;
        let pressed = response.is_pointer_button_down_on();
        let (fill, ink) = if selected {
            (
                kit::colour(if pressed {
                    palette::AMBER_DIM
                } else {
                    palette::AMBER
                }),
                palette::ON_AMBER,
            )
        } else {
            (white(if pressed { 0.18 } else { 0.06 }), palette::TEXT)
        };
        if selected {
            painter.add(egui::Shape::convex_polygon(
                kit::cut_outline(rect, 10.0),
                fill,
                egui::Stroke::NONE,
            ));
        } else {
            painter.rect_filled(rect, 0.0, fill);
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, kit::colour(palette::STROKE_CONTROL)),
                egui::StrokeKind::Inside,
            );
        }
        let face = if selected {
            Face::Condensed
        } else {
            Face::CondensedLight
        };
        let name = kit::text(&painter, name, size::BUTTON, face, 0.04, None);
        painter.galley(rect.center() - name.size() * 0.5, name, kit::colour(ink));
        if selected && menu.chosen() == STRIP && pad_seen(ui.ctx()) {
            kit::ring(&painter, rect, Ring::Outside);
        }
    }
}

/// **Options on the whole frame**: the tabs, the rows in a finger's
/// scroll, the explanation beside them, BACK in the bottom bar.
#[allow(clippy::too_many_lines)]
fn draw_options(
    ui: &mut egui::Ui,
    frame: Frame,
    menu: MissionMenu,
    situation: Situation,
) -> Pointer {
    let mut pointer = Pointer::default();
    let painter = ui.painter().clone();
    let open = menu.tab(situation);

    let names: Vec<&str> = tabs(situation).into_iter().map(Tab::name).collect();
    let at = menu.tab.min(names.len() - 1);
    tab_strip(ui, frame, &names, at, menu, &mut pointer);

    // The rows, in a scroll a finger drags.
    let [rx, ry, rw] = OPTION_ROWS;
    let area = frame.rect(rx, ry, rw, ROWS_BOTTOM - ry + frame.extra());
    let entries = entries(open, situation);
    let content: f32 = entries
        .iter()
        .map(|e| match e {
            Entry::Heading(_) => HEADING,
            Entry::Setting(_) => kit::ROW_TWO,
        })
        .sum();
    let moved = {
        let id = egui::Id::new("mission-menu-touch-chosen");
        let now = (menu.page(), menu.tab, menu.chosen());
        let last = ui.ctx().data(|d| d.get_temp::<(Page, usize, usize)>(id));
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
        last != Some(now)
    };
    let mut rows_ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
    rows_ui.set_clip_rect(area);
    egui::ScrollArea::vertical()
        .id_salt(("mission-menu-touch-rows", menu.tab))
        .max_height(area.height())
        .auto_shrink([false, false])
        .show(&mut rows_ui, |ui| {
            let (space, _) = ui.allocate_exact_size(egui::vec2(rw, content), egui::Sense::hover());
            let painter = ui.painter().clone();
            let mut top = space.top();
            let mut item = STRIP;
            for entry in &entries {
                let setting = match entry {
                    Entry::Heading(text) => {
                        let heading = kit::text(
                            &painter,
                            &text.to_uppercase(),
                            size::LABEL,
                            Face::CondensedLight,
                            0.12,
                            None,
                        );
                        painter.galley(
                            egui::pos2(space.left() + 4.0, top + HEADING - heading.size().y - 4.0),
                            heading,
                            kit::colour(palette::AMBER_DIM),
                        );
                        top += HEADING;
                        continue;
                    }
                    Entry::Setting(setting) => *setting,
                };
                item += 1;
                let rect = egui::Rect::from_min_size(
                    egui::pos2(space.left(), top),
                    egui::vec2(rw, kit::ROW_TWO),
                );
                top += kit::ROW_TWO;
                let chosen = item == menu.chosen();
                if chosen && moved {
                    ui.scroll_to_rect(rect, None);
                }
                let shown = chosen && pad_seen(ui.ctx());
                if let Some(click) = option_row(ui, &painter, rect, item, setting, shown, situation)
                {
                    pointer.clicked = Some(click);
                }
            }
        });

    // The explanation beside the rows.
    let [ex, ew] = EXPLAIN;
    let panel = frame.rect(ex, ry, ew, ROWS_BOTTOM - ry + frame.extra());
    painter.rect_filled(
        panel,
        0.0,
        egui::Color32::from_rgba_unmultiplied(6, 6, 8, 224),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(panel.min, egui::vec2(ew, 2.0)),
        0.0,
        kit::colour(palette::AMBER),
    );
    let (name, words) = match menu.chosen_setting(situation) {
        Some(setting) => (setting_label(setting).to_owned(), strip(setting, situation)),
        None => (open.name().to_owned(), tab_about(open).to_owned()),
    };
    let wrap = ew - 32.0;
    let name = kit::text(
        &painter,
        &name,
        size::PANEL_TITLE,
        Face::Condensed,
        0.06,
        Some(wrap),
    );
    let name_height = name.size().y;
    painter.galley(
        panel.min + egui::vec2(16.0, 14.0),
        name,
        kit::colour(palette::TEXT_TITLE),
    );
    let body = kit::text(&painter, &words, size::BODY, Face::Body, 0.0, Some(wrap));
    let body_at = panel.min + egui::vec2(16.0, 14.0 + name_height + 8.0);
    painter.with_clip_rect(panel.shrink(8.0)).galley(
        body_at,
        body,
        kit::colour(palette::TEXT_BODY),
    );

    // BACK in the bottom bar.
    let bar = kit::bottom_bar(ui, frame, Some("BACK"));
    if bar.back.as_ref().is_some_and(egui::Response::clicked) {
        pointer.clicked = Some(Click::Back);
    }
    pad_hints(&painter, frame, "BACK");
    pointer
}

/// One setting's row: the label (and a greyed row's reason under it) on
/// the left, the value on the right; answer what was pressed.
fn option_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: egui::Rect,
    item: usize,
    setting: Setting,
    chosen: bool,
    situation: Situation,
) -> Option<Click> {
    let mut clicked = None;
    let reason = locked(setting, situation);
    let greyed = reason.is_some();
    // The row first, so the value's own hits lie over it.
    let row = ui.interact(
        rect,
        ui.id().with(("mission-menu-line", item)),
        egui::Sense::click(),
    );
    if row.clicked() {
        clicked = Some(Click::Item(item));
    }
    let fill = if row.is_pointer_button_down_on() {
        white(0.14)
    } else if chosen {
        amber(0.10)
    } else {
        white(0.03)
    };
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        white(0.10),
    );
    if chosen {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
            0.0,
            kit::colour(palette::AMBER),
        );
    }
    let cy = rect.center().y;
    let edge = rect.right() - 8.0;
    let value_ink = if greyed {
        palette::TEXT_DISABLED
    } else {
        palette::AMBER
    };
    let value = |change: Change| Some(Click::Value(item, change));
    let hit = |ui: &mut egui::Ui, at: egui::Rect, name: (&str, usize), sense: egui::Sense| {
        ui.interact(at, ui.id().with(("mission-menu-value", item, name)), sense)
    };
    // **The kit's stepper** (a number, or more than four choices; board 4,
    // decision 2): one pad stop, the row's; Left and Right step it there.
    let stepped = |ui: &mut egui::Ui, words: &str, lower: bool, higher: bool| -> Option<i8> {
        kit::stepper(
            ui,
            ui.id().with(("mission-menu-stepper", item)),
            edge,
            cy,
            words,
            kit::colour(value_ink),
            lower,
            higher,
            !greyed,
        )
    };
    // A track's words past its figure (field of view's "(85 degrees
    // across)"): under the label, as the stepper shows the figure alone.
    let mut detail = None;
    let value_left;
    match control(setting, situation) {
        Control::Choices { labels, at } => {
            let w = cell_width(labels.len());
            let total = labels.len() as f32 * (w + CELL_GAP) - CELL_GAP;
            if labels.len() > 4 {
                let words = at.map_or("CUSTOM", |at| labels[at].as_str());
                value_left = edge - kit::STEPPER_WIDTH;
                if let Some(by) = stepped(ui, words, at != Some(0), at != Some(labels.len() - 1)) {
                    clicked = value(Change::Step(by));
                }
            } else {
                value_left = edge - total;
                for (index, label) in labels.iter().enumerate() {
                    let cell = egui::Rect::from_min_size(
                        egui::pos2(value_left + index as f32 * (w + CELL_GAP), cy - 24.0),
                        egui::vec2(w, 48.0),
                    );
                    let response = hit(ui, cell, ("choice", index), egui::Sense::click());
                    if response.clicked() && !greyed {
                        clicked = value(Change::Choose(index));
                    }
                    let on = Some(index) == at;
                    let pressed = response.is_pointer_button_down_on() && !greyed;
                    let (fill, stroke, ink) = match (on, greyed) {
                        (true, false) => (
                            kit::colour(if pressed {
                                palette::AMBER_DIM
                            } else {
                                palette::AMBER
                            }),
                            egui::Color32::TRANSPARENT,
                            palette::ON_AMBER,
                        ),
                        (true, true) => (white(0.02), white(0.10), palette::TEXT_MUTED),
                        (false, true) => (white(0.02), white(0.10), palette::TEXT_DISABLED),
                        (false, false) => (
                            white(if pressed { 0.18 } else { 0.06 }),
                            kit::colour(palette::STROKE_CONTROL),
                            palette::TEXT,
                        ),
                    };
                    painter.rect_filled(cell, 0.0, fill);
                    if stroke != egui::Color32::TRANSPARENT {
                        painter.rect_stroke(
                            cell,
                            0.0,
                            egui::Stroke::new(1.0, stroke),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let face = if on {
                        Face::Condensed
                    } else {
                        Face::CondensedLight
                    };
                    let words = kit::text(painter, label, size::CHIP, face, 0.04, None);
                    painter.with_clip_rect(cell).galley(
                        cell.center() - words.size() * 0.5,
                        words,
                        kit::colour(ink),
                    );
                }
            }
        }
        Control::Track {
            low,
            high,
            mark: _,
            value: number,
            words,
        } => {
            // **A number is a stepper** (board 4, decision 2; the kit: no
            // slider inside a scroll area): the figure in the stepper,
            // what follows it under the label.
            let (figure, rest) = track_words(&words);
            detail = rest;
            value_left = edge - kit::STEPPER_WIDTH;
            if let Some(by) = stepped(ui, &figure, number > low, number < high) {
                clicked = value(Change::Step(by));
            }
        }
        Control::Steps {
            words,
            lower,
            higher,
        } => {
            value_left = edge - kit::STEPPER_WIDTH;
            if let Some(by) = stepped(ui, &words, lower, higher) {
                clicked = value(Change::Step(by));
            }
        }
    }
    // The label, wrapped to what the value leaves, and a greyed row's
    // reason as a second line in red (board 4, decision 4).
    let room = (value_left - rect.left() - 28.0).max(80.0);
    let ink = if greyed {
        palette::TEXT_MUTED
    } else {
        palette::TEXT
    };
    let label = kit::text(
        painter,
        setting_label(setting),
        size::BODY,
        Face::Body,
        0.0,
        Some(room),
    );
    let sub_ink = if reason.is_some() {
        palette::MONEY_NEG
    } else {
        palette::TEXT_MUTED
    };
    let sub = reason
        .as_deref()
        .or(detail.as_deref())
        .map(|why| kit::text(painter, why, size::LABEL, Face::Body, 0.0, None));
    let block = label.size().y + sub.as_ref().map_or(0.0, |s| 2.0 + s.size().y.min(16.0));
    let top = cy - block * 0.5;
    let label_height = label.size().y;
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(value_left - 8.0, rect.max.y));
    painter.with_clip_rect(clip).galley(
        egui::pos2(rect.left() + 12.0, top),
        label,
        kit::colour(ink),
    );
    if let Some(sub) = sub {
        painter.with_clip_rect(clip).galley(
            egui::pos2(rect.left() + 12.0, top + label_height + 2.0),
            sub,
            kit::colour(sub_ink),
        );
    }
    clicked
}

/// **A track's words split for the stepper**: the figure before " (" in
/// the stepper, the words in the brackets for the line under the label
/// ("60\u{b0} (85\u{b0} across)" is "60\u{b0}" and "85\u{b0} across").
fn track_words(words: &str) -> (String, Option<String>) {
    match words.split_once(" (") {
        Some((figure, rest)) => (
            figure.to_uppercase(),
            Some(rest.trim_end_matches(')').to_owned()),
        ),
        None => (words.to_uppercase(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A campaign contract's Enhanced flight that can restart as Classic:
    /// the six rows.
    const FLIGHT: Situation = Situation {
        shell_behind: true,
        campaign: true,
        flies_again: false,
        coop: None,
        over: false,
        cockpit: Some(crate::cockpit_modes::Mode::Active),
        displays_in_view: true,
        vr: false,
        restart_as: Some(Side::Classic),
        remade_cockpit: true,
        classic_look: false,
        controls: controls::Offered {
            devices: false,
            touch: true,
            last: controls::Source::Touch,
        },
    };

    /// One pass of the menu on a touch host at `size` with `events`: what
    /// the pointer did, the pressables of the pass before, the no-press
    /// rect.
    fn pass(
        host: &mut crate::ui::UiHost,
        size: (u32, u32),
        menu: MissionMenu,
        events: Vec<egui::Event>,
    ) -> (Pointer, Vec<(egui::Id, egui::Rect)>, egui::Rect) {
        host.push_events(events);
        let mut out = (Pointer::default(), Vec::new(), egui::Rect::NOTHING);
        host.run(size, |context| {
            out.1 = kit::pressables(context);
            out.2 = Frame::of(context).nopress();
            out.0 = super::super::draw(context, menu, FLIGHT, "Training Campaign, mission 1");
        });
        out
    }

    /// Every page of the menu: the rows, each question, each Options tab.
    fn pages() -> Vec<MissionMenu> {
        let mut pages = Vec::new();
        let mut menu = MissionMenu::default();
        menu.open();
        pages.push(menu);
        for row in 3..6 {
            let mut asked = menu;
            asked.take(row, FLIGHT);
            pages.push(asked);
        }
        for tab in tabs(FLIGHT) {
            let mut options = MissionMenu::default();
            options.show_options(tab, FLIGHT);
            pages.push(options);
        }
        pages
    }

    /// **Every page fits every display** (the census: PAUSED cut at the
    /// top, the card against the bottom, Options' rows clipped): each
    /// pressable lies inside the no-press edge.
    #[test]
    fn every_page_fits_every_display() {
        for (size, density) in kit::DISPLAYS {
            for menu in pages() {
                let mut host = kit::test_host(720.0, density);
                pass(&mut host, size, menu, Vec::new());
                let (_, pressables, nopress) = pass(&mut host, size, menu, Vec::new());
                assert!(!pressables.is_empty(), "{:?}", menu.page());
                for (_, rect) in pressables {
                    assert!(
                        nopress.contains_rect(rect),
                        "{size:?} {:?}: {rect:?} outside {nopress:?}",
                        menu.page()
                    );
                    assert!(
                        rect.height() >= 47.9 || menu.page() == Page::Options,
                        "{rect:?}"
                    );
                }
            }
        }
    }

    fn click(at: egui::Pos2) -> [Vec<egui::Event>; 4] {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            Vec::new(),
        ]
    }

    /// **The last-tapped row keeps no tint** (the phone, touch-1's run):
    /// after a finger's press the pad's choice does not show; a pad step
    /// (the choice moving with no finger) or a key shows it again.
    #[test]
    fn the_pads_choice_shows_once_the_pad_is_used() {
        let (phone, density) = kit::DISPLAYS[0];
        let mut menu = MissionMenu::default();
        menu.open();
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, menu, Vec::new());
        let (_, rows, _) = pass(&mut host, phone, menu, Vec::new());
        let seen = |host: &crate::ui::UiHost| super::pad_seen(host.context());
        assert!(!seen(&host), "nothing shows before the pad is used");
        let mut rects: Vec<egui::Rect> = rows.iter().map(|(_, r)| *r).collect();
        rects.sort_by(|a, b| a.top().total_cmp(&b.top()));
        for events in click(rects[1].center()) {
            pass(&mut host, phone, menu, events);
        }
        // The tap's row is the choice now: still no tint.
        menu.key(MenuKey::Down, FLIGHT);
        pass(&mut host, phone, menu, Vec::new());
        assert!(!seen(&host), "a choice a finger made shows no tint");
        for _ in 0..3 {
            pass(&mut host, phone, menu, Vec::new());
        }
        assert!(!seen(&host));
        // A pad step: the choice moves with no finger near.
        menu.key(MenuKey::Down, FLIGHT);
        pass(&mut host, phone, menu, Vec::new());
        assert!(seen(&host), "a pad step shows the choice");
        for events in click(rects[0].center()) {
            pass(&mut host, phone, menu, events);
        }
        assert!(!seen(&host), "a finger hides it again");
    }

    /// **A row is pressed, not hovered** (board 2, decision 7): resting the
    /// pointer on a row chooses nothing, and a press takes it. The rows
    /// keep their order down the panel, each 56 high.
    #[test]
    fn a_row_is_pressed_not_hovered() {
        let (phone, density) = kit::DISPLAYS[0];
        let mut menu = MissionMenu::default();
        menu.open();
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, menu, Vec::new());
        let (_, rows, _) = pass(&mut host, phone, menu, Vec::new());
        assert_eq!(rows.len(), MissionMenu::rows(FLIGHT).len());
        let mut rects: Vec<egui::Rect> = rows.iter().map(|(_, r)| *r).collect();
        rects.sort_by(|a, b| a.top().total_cmp(&b.top()));
        assert!(
            rects
                .iter()
                .all(|r| (r.height() - row_height(rects.len())).abs() < 0.01)
        );
        assert!(row_height(6) >= 48.0 && row_height(5) == 56.0);
        let options = rects[1].center();
        let (pointer, _, _) = pass(
            &mut host,
            phone,
            menu,
            vec![egui::Event::PointerMoved(options)],
        );
        assert_eq!(pointer.hovered, None);
        let mut taken = Vec::new();
        for events in click(options) {
            taken.extend(pass(&mut host, phone, menu, events).0.clicked);
        }
        assert_eq!(taken, [Click::Item(1)]);
    }

    /// **The question puts CANCEL on top**, and a press on it is CANCEL's
    /// item; the destructive one under it.
    #[test]
    fn the_question_stacks_cancel_above_the_danger() {
        let (phone, density) = kit::DISPLAYS[0];
        let mut menu = MissionMenu::default();
        menu.open();
        menu.take(4, FLIGHT);
        assert_eq!(menu.page(), Page::Confirm(Row::Abort));
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, menu, Vec::new());
        let (_, buttons, _) = pass(&mut host, phone, menu, Vec::new());
        let mut rects: Vec<egui::Rect> = buttons.iter().map(|(_, r)| *r).collect();
        rects.sort_by(|a, b| a.top().total_cmp(&b.top()));
        assert_eq!(rects.len(), 2);
        let mut taken = Vec::new();
        for events in click(rects[0].center()) {
            taken.extend(pass(&mut host, phone, menu, events).0.clicked);
        }
        assert_eq!(taken, [Click::Item(CANCEL)]);
    }

    /// **Options' BACK** sits at the bottom bar's left and steps back; a
    /// row's label chooses the row (it explains it).
    #[test]
    fn options_back_and_a_rows_label() {
        let (phone, density) = kit::DISPLAYS[0];
        let mut menu = MissionMenu::default();
        menu.show_options(Tab::Graphics, FLIGHT);
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, menu, Vec::new());
        pass(&mut host, phone, menu, Vec::new());
        let back = host
            .context()
            .read_response(egui::Id::new("touch-bottom-back"))
            .expect("BACK")
            .rect;
        let mut taken = Vec::new();
        for events in click(back.center()) {
            taken.extend(pass(&mut host, phone, menu, events).0.clicked);
        }
        assert_eq!(taken, [Click::Back]);
        // The first row's label, at its left.
        let label = Frame::of(host.context()).at(OPTION_ROWS[0] + 30.0, OPTION_ROWS[1] + 28.0);
        let mut taken = Vec::new();
        for events in click(label) {
            taken.extend(pass(&mut host, phone, menu, events).0.clicked);
        }
        assert_eq!(taken, [Click::Item(1)]);
    }

    /// **A track is the kit's stepper** (board 4: a number is a stepper; no
    /// slider in the rows' scroll), on the 16:10 tablet, whose taller page
    /// shows the Graphics tab's sixth row. Field of view (60, inside 45 to
    /// 80; a run with no settings file holds it for itself): - and + step it.
    /// Render scale, the third row, greyed in such a run: its stepper takes
    /// nothing, the press only chooses the row. The figure in the stepper,
    /// its words under the label.
    #[test]
    fn a_track_is_a_stepper() {
        let (tablet, density) = kit::DISPLAYS[2];
        let mut menu = MissionMenu::default();
        menu.show_options(Tab::Graphics, FLIGHT);
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, tablet, menu, Vec::new());
        pass(&mut host, tablet, menu, Vec::new());
        let row = |i: f32| OPTION_ROWS[1] + 56.0 * i + 28.0;
        let edge = OPTION_ROWS[0] + OPTION_ROWS[2] - 8.0;
        let frame = Frame::of(host.context());
        let press = |host: &mut crate::ui::UiHost, x: f32, y: f32| {
            let mut taken = Vec::new();
            for events in click(frame.at(x, y)) {
                taken.extend(pass(host, tablet, menu, events).0.clicked);
            }
            taken
        };
        let [lower, _, higher] = kit::stepper_rects(edge, row(5.0));
        let down = press(&mut host, lower.center().x, row(5.0));
        assert!(
            matches!(down.as_slice(), [Click::Value(_, Change::Step(-1))]),
            "{down:?}"
        );
        let up = press(&mut host, higher.center().x, row(5.0));
        assert!(
            matches!(up.as_slice(), [Click::Value(_, Change::Step(1))]),
            "{up:?}"
        );
        let greyed = press(&mut host, lower.center().x, row(2.0));
        assert!(
            !greyed.iter().any(|c| matches!(c, Click::Value(..))),
            "a greyed stepper takes nothing: {greyed:?}"
        );
        assert_eq!(
            track_words("60\u{b0} (85\u{b0} across)"),
            ("60\u{b0}".to_owned(), Some("85\u{b0} across".to_owned()))
        );
        assert_eq!(
            track_words("100% (off)"),
            ("100%".to_owned(), Some("off".to_owned()))
        );
        assert_eq!(track_words("1.00"), ("1.00".to_owned(), None));
    }

    /// **The desktop menu is untouched**: off the fit frame the pointer
    /// still chooses what it hovers.
    #[test]
    fn the_desktop_menu_still_hovers() {
        let mut menu = MissionMenu::default();
        menu.open();
        let mut host = crate::ui::UiHost::new();
        let run = |host: &mut crate::ui::UiHost, events| {
            host.push_events(events);
            let mut pointer = Pointer::default();
            host.run((1280, 720), |context| {
                pointer = super::super::draw(context, menu, FLIGHT, "");
            });
            pointer
        };
        run(&mut host, Vec::new());
        let middle = egui::pos2(640.0, 360.0);
        let pointer = run(&mut host, vec![egui::Event::PointerMoved(middle)]);
        assert!(pointer.hovered.is_some());
    }
}
