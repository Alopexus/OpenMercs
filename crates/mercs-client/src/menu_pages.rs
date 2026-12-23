// **The main menu's pages**: the new career, the saves and the options, in
// the title's own style, and the controls they are made of.
//
// The owner asked for them on 2026-09-24, after the title's motion: the pages
// the title opens should carry the same look. They draw into the title's
// pane (`title_screen::Pane`), and the saves and the options draw the same
// contents in the career's frame when the Bridge opens them, so there is one
// page of each and two frames.
//
// Every control here is the column button's language at a page's scale: dark
// glass, an accent bar on its left, and an amber sweep that reaches across it
// as the pointer or the pad's focus lights it. Each takes the focus when its
// page has just arrived and it is the page's first control, so a pad lands
// inside the page and a keyboard can type a name at once.

use super::title_screen::{FOCUS_FIRST, Part, STILL, ease_out, gradient, ink, mix, tracked};
use super::*;

/// A page control's height, and the page's buttons'.
const ROW_HEIGHT: f32 = 46.0;
const BUTTON_HEIGHT: f32 = 50.0;
/// How long a control takes to light.
const HOVER_SECONDS: f32 = 0.14;
/// The widest a name field is drawn.
const FIELD_WIDTH: f32 = 560.0;

/// Carry a shell action's effect out to the loop.
fn act(produced: Effect, effect: &mut Option<Effect>) {
    if !matches!(produced, Effect::None) {
        *effect = Some(produced);
    }
}

// ------------------------------------------------------------ the new career

/// The new career: the company's name, the commander's, and the ruleset.
/// The mode is the button that opened it, so each of the title's two career
/// buttons has a page of its own.
pub(super) fn new_career(
    ui: &mut Ui,
    shell: &mut Shell,
    archive: &Archive,
    part: Part,
    notice: &Option<String>,
    effect: &mut Option<Effect>,
) {
    if ui::touch::kit::fitted(ui.ctx()) {
        touch_new_career(ui, shell, archive, part, notice, effect);
        return;
    }
    match part {
        Part::Body => {
            note(
                ui,
                if shell.form.mode == Mode::MercenaryCommander {
                    "Manage contracts, crew, finances and repairs."
                } else {
                    "Fly a story campaign without managing a company."
                },
            );
            ui.add_space(22.0);
            field(ui, "Company name", &mut shell.form.unit_name, "");
            ui.add_space(16.0);
            field(ui, "Commander", &mut shell.form.player_name, "");
            ui.add_space(24.0);
            section(ui, "Ruleset");
            if let Some(preset) = segments(
                ui,
                &[(Preset::Classic, "CLASSIC"), (Preset::Enhanced, "ENHANCED")],
                shell.form.preset,
            ) {
                shell.form.preset = preset;
            }
            ui.add_space(8.0);
            note(
                ui,
                "Classic keeps the original rules. Enhanced revises them.",
            );
        }
        Part::Footer => {
            notice_text(ui, notice);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "FOUND THE COMPANY", Kind::Primary) {
                    act(shell.found_company(archive), effect);
                }
            });
        }
    }
}

/// **The new career on the touch frame** (board 1b, `NewCareer`): the
/// note; COMPANY NAME and COMMANDER side by side, 268 wide, each label over
/// its field; RULESET's two segments, 144 x 48; its note. The footer: BACK
/// (the pane's) at the left, FOUND THE COMPANY (the primary, 56 high) at
/// the right, and the notice ("The company needs a name.") between them,
/// wrapped there, covering neither.
fn touch_new_career(
    ui: &mut Ui,
    shell: &mut Shell,
    archive: &Archive,
    part: Part,
    notice: &Option<String>,
    effect: &mut Option<Effect>,
) {
    use ui::touch::kit;
    match part {
        Part::Body => {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 0.0);
            touch_note(
                ui,
                if shell.form.mode == Mode::MercenaryCommander {
                    "Manage contracts, crew, finances and repairs."
                } else {
                    "Fly a story campaign without managing a company."
                },
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    touch_field(ui, "Company name", &mut shell.form.unit_name, "", false, TOUCH_FIELD_WIDTH);
                });
                ui.vertical(|ui| {
                    touch_field(ui, "Commander", &mut shell.form.player_name, "", false, TOUCH_FIELD_WIDTH);
                });
            });
            ui.add_space(24.0);
            touch_label(ui, "Ruleset");
            ui.add_space(6.0);
            if let Some(preset) = touch_segments(
                ui,
                &[(Preset::Classic, "CLASSIC"), (Preset::Enhanced, "ENHANCED")],
                shell.form.preset,
            ) {
                shell.form.preset = preset;
            }
            ui.add_space(8.0);
            touch_note(
                ui,
                "Classic keeps the original rules. Enhanced revises them.",
            );
        }
        Part::Footer => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "FOUND THE COMPANY", Kind::Primary) {
                    act(shell.found_company(archive), effect);
                }
                if let Some(text) = notice {
                    ui.add_space(kit::GAP * 2.0);
                    let width = (ui.available_width() - kit::GAP * 2.0).max(80.0);
                    let galley = kit::text(
                        ui.painter(),
                        text,
                        kit::size::BODY,
                        kit::Face::Body,
                        0.0,
                        Some(width),
                    );
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(width, galley.size().y),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .galley(rect.left_top(), galley, colour(palette::AMBER_BRIGHT));
                }
            });
        }
    }
}

/// The touch frame's name field: 268 wide (board 1b).
const TOUCH_FIELD_WIDTH: f32 = 268.0;

/// A touch label over a control: 12 condensed 600, +.12em, amber.dim.
fn touch_label(ui: &mut Ui, text: &str) {
    use ui::touch::kit;
    let galley = kit::text(
        ui.painter(),
        &text.to_uppercase(),
        kit::size::LABEL,
        kit::Face::CondensedLight,
        0.12,
        None,
    );
    let (rect, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    ui.painter()
        .galley(rect.min, galley, colour(palette::AMBER_DIM));
}

/// A touch note: 14 body on a 20 line, the body's ink, wrapped to the
/// width there is.
fn touch_note(ui: &mut Ui, text: &str) {
    use ui::touch::kit;
    let galley = kit::text(
        ui.painter(),
        text,
        kit::size::BODY,
        kit::Face::Body,
        0.0,
        Some(ui.available_width()),
    );
    let (rect, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    ui.painter()
        .galley(rect.min, galley, colour(palette::TEXT_BODY));
}

/// **A touch text field** (`touch.field`): its label over it (6 apart), a
/// 48-high box `width` wide, the text 16 body, 12 in; the whole box the
/// field's target. A tap opens the game's keyboard on it ([`crate::osk`]).
fn touch_field(
    ui: &mut Ui,
    label: &str,
    text: &mut String,
    hint: &str,
    secret: bool,
    width: f32,
) -> egui::Response {
    use ui::touch::kit;
    touch_label(ui, label);
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, kit::ROW_ONE), egui::Sense::hover());
    // The field's fill goes under its text, set once its state is known.
    let under = ui.painter().add(egui::Shape::Noop);
    let response = ui.put(
        rect,
        egui::TextEdit::singleline(text)
            .frame(false)
            .margin(egui::Margin::symmetric(12, 0))
            .min_size(rect.size())
            .font(egui::FontId::new(16.0, egui::FontFamily::Name("body-400".into())))
            .text_color(colour(palette::TEXT))
            .hint_text(RichText::new(hint).color(colour(palette::TEXT_MUTED)))
            .desired_width(rect.width())
            .vertical_align(Align::Center)
            .password(secret),
    );
    let response = ui::follow_focus(response);
    claim_focus(ui, &response);
    crate::osk::offer(ui.ctx(), &response, label, text, secret);
    let open = response.has_focus() || response.is_pointer_button_down_on();
    let painter = ui.painter();
    // The field's black and its edge, the edge amber while it is the one
    // being typed in; the pressed look (`pressed.field`).
    let (fill, stroke) = if response.is_pointer_button_down_on() {
        (egui::Color32::from_rgb(0x15, 0x16, 0x1A), egui::Color32::from_white_alpha(102))
    } else if open {
        (colour(palette::FIELD_BLACK), colour(palette::AMBER))
    } else {
        (colour(palette::FIELD_BLACK), colour(palette::STROKE_CONTROL))
    };
    painter.set(under, egui::Shape::rect_filled(rect, 0.0, fill));
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    response
}

/// Touch segments (`touch.segment`): 144 x 48, 8 apart; the chosen amber,
/// the rest glass, pressed from touch-down.
fn touch_segments<T: Copy + PartialEq>(ui: &mut Ui, choices: &[(T, &str)], value: T) -> Option<T> {
    use ui::touch::kit;
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = kit::GAP;
        for (choice, text) in choices {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(144.0, kit::ROW_ONE), egui::Sense::click());
            let response = ui::follow_focus(response);
            let selected = *choice == value;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, *text)
            });
            claim_focus(ui, &response);
            let pressed = response.is_pointer_button_down_on();
            let look = match (selected, pressed) {
                (true, false) => kit::look(kit::Kind::Primary, kit::State::Rest),
                (true, true) => kit::look(kit::Kind::Primary, kit::State::Pressed),
                (false, true) => kit::look(kit::Kind::Glass, kit::State::Pressed),
                (false, false) => kit::look(kit::Kind::Glass, kit::State::Rest),
            };
            let painter = ui.painter();
            painter.rect_filled(rect, 0.0, look.fill);
            if look.stroke != egui::Color32::TRANSPARENT {
                painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, look.stroke), egui::StrokeKind::Inside);
            }
            let face = if selected { kit::Face::Condensed } else { kit::Face::CondensedLight };
            let galley = kit::text(painter, text, kit::size::BUTTON, face, 0.08, None);
            painter.galley(rect.center() - galley.size() * 0.5, galley, look.ink);
            if response.clicked() && !selected {
                chosen = Some(*choice);
            }
        }
    });
    chosen
}

// ----------------------------------------------------------------- the saves

/// The saved careers to load or delete, and, with a career open, a slot to
/// save it in.
///
/// **The list scrolls in its own area, with a bar beside it** (the owner,
/// 2026-12-19: with many saves the list ran off the screen and its buttons
/// with it). The body is the list and, with a career open, the slot's name
/// under it, fitted to the height its host gives it ([`saves_page`], the
/// title's pane): the list takes what the name leaves. SAVE HERE, DELETE
/// and LOAD are the footer's, a row its host keeps under the body.
pub(super) fn saves(
    ui: &mut Ui,
    shell: &mut Shell,
    view: &mercs_shell::shell::SaveLoadView,
    part: Part,
    notice: &Option<String>,
    effect: &mut Option<Effect>,
) {
    match part {
        Part::Body => saves_body(ui, shell, view, view.can_save, true),
        Part::Footer => {
            // Right to left: LOAD at the right, then DELETE and SAVE HERE,
            // and a notice in what is left, cut short rather than pushing
            // a button off the row.
            // **The pad's panel** (LT and RT) of the row, starting on LOAD
            // rather than its left-most (DELETE acts at once).
            let mut load = None;
            let row = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !view.slots.is_empty() {
                    load = Some(ui.next_auto_id());
                    if action(ui, "LOAD", Kind::Primary) {
                        act(shell.load_selected(), effect);
                    }
                    if action(ui, "DELETE", Kind::Danger) {
                        act(shell.delete_selected(), effect);
                    }
                }
                if view.can_save && action(ui, "SAVE HERE", Kind::Secondary) {
                    act(shell.save_here(), effect);
                }
                if let Some(text) = notice {
                    ui.add_space(16.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(text)
                                .font(ui::font_id(&type_ramp::BODY))
                                .color(colour(palette::AMBER_BRIGHT)),
                        )
                        .truncate(),
                    );
                }
            });
            match load {
                Some(load) => ui::pad_panel_from(ui, "saves-actions", row.response.rect, load),
                None => ui::pad_panel(ui, "saves-actions", row.response.rect),
            }
        }
    }
}

/// The saves' heading (with `heading`) and list and, with `name`, the
/// slot's name under the list. The list takes the height the name leaves
/// ([`save_list`]).
fn saves_body(
    ui: &mut Ui,
    shell: &mut Shell,
    view: &mercs_shell::shell::SaveLoadView,
    name: bool,
    heading: bool,
) {
    if heading {
        section(ui, "Saved careers");
    }
    if view.slots.is_empty() {
        note(ui, "No saves yet.");
    }
    // The slot's name under the list, as tall as it was drawn last.
    let touch = ui::touch::kit::fitted(ui.ctx());
    let under_id = egui::Id::new(("saves-under", touch));
    let under = if name {
        ui.ctx()
            .data(|d| d.get_temp::<f32>(under_id))
            .unwrap_or(if touch { 86.0 } else { 96.0 })
    } else {
        0.0
    };
    let room = ui.available_height();
    let height = if room.is_finite() {
        (room - under).max(SAVE_ROW_STRIDE * 1.5)
    } else {
        f32::INFINITY
    };
    if !view.slots.is_empty() {
        save_list(ui, shell, view, height);
    }
    if name {
        let top = ui.min_rect().bottom();
        ui.add_space(SAVE_NAME_GAP);
        slot_name(ui, shell, view);
        let drawn = ui.min_rect().bottom() - top;
        ui.ctx().data_mut(|d| d.insert_temp(under_id, drawn));
    }
}

/// The name to save the career's slot under.
fn slot_name(ui: &mut Ui, shell: &mut Shell, view: &mercs_shell::shell::SaveLoadView) {
    let mut entry = view.slot_name_entry.clone();
    let hint = view.current_slot.clone().unwrap_or_default();
    if field(ui, "Slot name", &mut entry, &hint).changed() {
        shell.set_slot_name(&entry);
    }
}

/// A save's row and the space under it.
const SAVE_ROW_STRIDE: f32 = 62.0 + 6.0;
/// The space between the list and the slot's name under it.
const SAVE_NAME_GAP: f32 = 14.0;
/// The space between the body and the footer's row on the career's page.
const SAVE_FOOTER_GAP: f32 = 12.0;
/// The saves list's scroll bar: its width, and its gap from the rows.
const SAVE_BAR: f32 = 10.0;
const SAVE_BAR_GAP: f32 = 8.0;
/// The career's footer row on the touch frame, with the slot's name in it:
/// its height (the name's label over its box), and the name's width.
const SAVE_NAME_ROW: f32 = 76.0;
const SAVE_NAME_WIDTH: f32 = 300.0;

/// **The saves on the career's own page** (from the Bridge's SAVE): the
/// body in the height given, less the footer's row, and the row under it,
/// where it stays however many saves there are.
pub(super) fn saves_page(
    ui: &mut Ui,
    shell: &mut Shell,
    view: &mercs_shell::shell::SaveLoadView,
    effect: &mut Option<Effect>,
) {
    // On the touch frame the page is too short for the name under the
    // list: it goes in the footer's row, at the buttons' left, and the
    // list goes without its heading.
    let touch = ui::touch::kit::fitted(ui.ctx());
    let name_in_row = touch && view.can_save;
    let footer = if name_in_row {
        SAVE_NAME_ROW
    } else if touch {
        ui::touch::kit::Kind::Primary.height()
    } else {
        BUTTON_HEIGHT
    };
    let width = ui.available_width();
    let room = (ui.available_height() - footer - SAVE_FOOTER_GAP).max(0.0);
    ui.allocate_ui_with_layout(
        egui::vec2(width, room),
        Layout::top_down(Align::Min),
        |ui| saves_body(ui, shell, view, view.can_save && !name_in_row, !touch),
    );
    ui.add_space(SAVE_FOOTER_GAP);
    ui.allocate_ui_with_layout(
        egui::vec2(width, footer),
        Layout::left_to_right(Align::Max),
        |ui| {
            if name_in_row {
                ui.allocate_ui_with_layout(
                    egui::vec2(SAVE_NAME_WIDTH, footer),
                    Layout::top_down(Align::Min),
                    |ui| slot_name(ui, shell, view),
                );
            }
            saves(ui, shell, view, Part::Footer, &None, effect);
        },
    );
}

/// **The saves list**, at most `height` high, in a scroll area of its own
/// with a bar beside it once it overflows: the wheel and a finger scroll it
/// as any list, the bar is dragged or pressed, and a pad's right stick
/// scrolls it ([`ui::pad_scroll`]). A row a pad or the keyboard moves the
/// focus to is centred, so the row after it is always partly in view: a
/// pad's step reaches only what is on screen (`UiHost::pad_target`), and
/// the walk goes on down the list. The selected row is brought into view
/// when the page opens and whenever the selection changes.
///
/// The list sets its own offset, from the last pass's rows, before it is
/// drawn: a pad's step moves the focus between passes (which the toolkit
/// does not count as gaining it), and a scroll asked for during a pass
/// came too late for the step after it on the touch frame.
fn save_list(ui: &mut Ui, shell: &mut Shell, view: &mercs_shell::shell::SaveLoadView, height: f32) {
    let id = egui::Id::new("saves-list");
    let row_id = |index: usize| id.with(("row", index));
    // The last pass's list: its view, its rows' height, the pass it was
    // drawn in, the selection then and its offset.
    let last = ui
        .ctx()
        .data(|d| d.get_temp::<SaveListPass>(id.with("last")));
    let pass = ui.ctx().cumulative_pass_nr();
    let overflows = last.is_some_and(|l| l.content > l.shown.height() + 0.5);
    // The control the focus was on in the last pass.
    let had = ui
        .ctx()
        .data(|d| d.get_temp::<Option<egui::Id>>(id.with("focus")))
        .flatten();
    let focused = ui.ctx().memory(egui::Memory::focused);
    let bar = if overflows {
        SAVE_BAR + SAVE_BAR_GAP
    } else {
        0.0
    };
    let width = ui.available_width() - bar;
    let mut offset = None;
    if let Some(l) = last
        && overflows
    {
        let count = view.slots.len().max(1);
        let stride = l.content / count as f32;
        // This pass's view: the height the list is given, unless its rows
        // are shorter (the slot's name under it was measured last pass).
        let view_height = height.min(l.content);
        let most = (l.content - view_height).max(0.0);
        // A row the focus has moved to, centred.
        let moved = (focused != had)
            .then(|| (0..view.slots.len()).find(|&i| focused == Some(row_id(i))))
            .flatten();
        if let Some(index) = moved {
            let centre = (index as f32 + 0.5) * stride - view_height * 0.5;
            offset = Some(centre.clamp(0.0, most));
        }
        // The selection, into view on a new visit or a new selection.
        if offset.is_none() && (l.pass + 1 < pass || l.selected != view.selected) {
            let top = view.selected.unwrap_or(0) as f32 * stride;
            let fits = (top + stride - view_height).max(0.0)..=top;
            if view.selected.is_some() && !fits.contains(&l.offset) {
                offset = Some(l.offset.clamp(*fits.start(), *fits.end()).clamp(0.0, most));
            }
        }
        // The bar's track, in this pass's place for the list: a press or a
        // drag on it puts the list's view there.
        let at = ui.available_rect_before_wrap().min;
        let shown = egui::Rect::from_min_size(at, egui::vec2(width, view_height));
        let track = bar_track(shown);
        let response = ui.interact(track, id.with("bar"), ui::POINTER_ONLY);
        if (response.dragged() || response.is_pointer_button_down_on())
            && let Some(at) = response.interact_pointer_pos()
        {
            let thumb = thumb_height(track, view_height, l.content);
            let travel = (track.height() - thumb).max(1.0);
            let share = ((at.y - track.top() - thumb * 0.5) / travel).clamp(0.0, 1.0);
            offset = Some(share * most);
        }
    }
    let mut area = egui::ScrollArea::vertical()
        .id_salt("saves-list")
        .max_height(height)
        .max_width(width)
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if let Some(offset) = offset {
        area = area.vertical_scroll_offset(offset);
    }
    let shown = area.show(ui, |ui| {
        ui.set_max_width(width);
        ui::pad_scroll(ui);
        for (index, slot) in view.slots.iter().enumerate() {
            let detail = format!(
                "{:?} · {} · {} Mechs · {} crew · {}{}",
                slot.mode,
                money(slot.balance),
                slot.mechs,
                slot.crew,
                slot.definition.as_deref().unwrap_or("no contract"),
                slot.campaign_year
                    .map_or(String::new(), |y| format!(" · {y}"))
            );
            let title = format!("{} · {}", slot.slot, slot.unit_name);
            let selected = Some(index) == view.selected;
            let row = slot_row_with(ui, Some(row_id(index)), selected, &title, &detail);
            if row.clicked() {
                shell.select_slot(index);
            }
            ui.add_space(6.0);
        }
    });
    // The pad's other panel (LT and RT): the list, back to its last row.
    ui::pad_panel(ui, "saves-list", shown.inner_rect);
    let content = shown.content_size.y;
    let focused = ui.ctx().memory(egui::Memory::focused);
    let drawn = SaveListPass {
        shown: shown.inner_rect,
        content,
        pass,
        selected: view.selected,
        offset: shown.state.offset.y,
    };
    ui.ctx().data_mut(|d| {
        d.insert_temp(id.with("focus"), focused);
        d.insert_temp(id.with("last"), drawn);
    });
    if content > shown.inner_rect.height() + 0.5 {
        let track = bar_track(shown.inner_rect);
        let thumb = thumb_height(track, shown.inner_rect.height(), content);
        let share = shown.state.offset.y / (content - shown.inner_rect.height());
        let top = track.top() + share.clamp(0.0, 1.0) * (track.height() - thumb);
        let held = ui
            .ctx()
            .read_response(id.with("bar"))
            .is_some_and(|r| r.hovered() || r.dragged());
        let painter = ui.painter();
        painter.rect_filled(track, 0.0, egui::Color32::from_black_alpha(96));
        painter.rect_stroke(
            track,
            0.0,
            egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(track.left(), top),
                egui::vec2(track.width(), thumb),
            ),
            0.0,
            colour(if held {
                palette::AMBER_BRIGHT
            } else {
                palette::AMBER_DIM
            }),
        );
    }
}

/// What a pass of the saves list leaves for the next ([`save_list`]).
#[derive(Clone, Copy)]
struct SaveListPass {
    /// The list's view.
    shown: egui::Rect,
    /// The rows' whole height.
    content: f32,
    /// The pass it was drawn in.
    pass: u64,
    /// The selected row then.
    selected: Option<usize>,
    /// How far down the rows the view was.
    offset: f32,
}

/// The saves list's scroll bar, beside the list's view `shown`.
fn bar_track(shown: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(shown.right() + SAVE_BAR_GAP, shown.top()),
        egui::pos2(shown.right() + SAVE_BAR_GAP + SAVE_BAR, shown.bottom()),
    )
}

/// The bar's thumb: the share of the list in view, at least 32 high.
fn thumb_height(track: egui::Rect, shown: f32, content: f32) -> f32 {
    (track.height() * shown / content.max(1.0)).clamp(32.0_f32.min(track.height()), track.height())
}

// --------------------------------------------------------------- the options

/// One of the options' switches: its line, whether it is on, and how to set it.
type Switch<'a> = (&'a str, bool, &'a dyn Fn(&mut Shell, bool));

/// **The Options page's tabs** (the owner's overhaul, 2026-09-26): the
/// ruleset, the presentation, this machine's graphics, the sound (since
/// 2026-12-24, before that the end of the presentation), and the controls,
/// where the page was one long column with the controls behind a button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    Gameplay,
    Presentation,
    Graphics,
    Sound,
    Controls,
    About,
}

const TABS: [(Tab, &str); 6] = [
    (Tab::Gameplay, "GAMEPLAY"),
    (Tab::Presentation, "PRESENTATION"),
    (Tab::Graphics, "GRAPHICS"),
    (Tab::Sound, "SOUND"),
    (Tab::Controls, "CONTROLS"),
    (Tab::About, "ABOUT"),
];

thread_local! {
    /// The tab open, but for Controls, which is the controls page's own
    /// `open` (`controls_page`), so everything that closes that page closes
    /// the tab too.
    static TAB: std::cell::Cell<Tab> = const { std::cell::Cell::new(Tab::Gameplay) };
}

/// The tab open now.
pub(super) fn open_tab() -> Tab {
    if crate::controls_page::with(|page| page.open) {
        Tab::Controls
    } else {
        TAB.with(std::cell::Cell::get)
    }
}

/// The page's first tab, as it opens.
pub(crate) fn reset_tab() {
    ALOPEX_TAPS.set(0);
    crate::reporting::clear_menu_notice();
    crate::reporting::relay::close();
    DETAIL.set(None);
    RETURN_ROW.set(None);
    show_tab(Tab::Gameplay);
    show_graphics_tab(crate::settings_rows::PageTab::Display);
}

/// Open a tab other than Controls, as its name on the strip does.
pub(crate) fn show_tab(tab: Tab) {
    TAB.with(|t| t.set(tab));
}

/// **A tab pressed** on the strip, the desktop's or the touch page's:
/// Controls opens the controls page, another tab closes it.
pub(super) fn choose_tab(tab: Tab) {
    ALOPEX_TAPS.set(0);
    DETAIL.set(None);
    RETURN_ROW.set(None);
    if tab == Tab::Controls {
        crate::controls_page::with(crate::controls_page::Page::open);
    } else {
        crate::controls_page::with(crate::controls_page::Page::close);
        TAB.with(|t| t.set(tab));
    }
}

/// The tab strip's tabs and their names, for the touch page's strip.
pub(super) const TAB_NAMES: [(Tab, &str); 6] = TABS;

/// **The tab strip**, across the top of the page: each tab's name in the
/// title's capitals, the open one bright and underlined in amber.
pub(super) fn tabs(ui: &mut Ui) {
    let open = open_tab();
    ui.horizontal(|ui| {
        let scale = (ui.available_width()/730.).clamp(0.56,1.);
        ui.spacing_mut().item_spacing.x = 23.0*scale;
        for (tab, text) in TABS {
            let label = tracked(ui.painter(), text, 22.0*scale, 0.06, true);
            let size = egui::vec2(label.size().x, label.size().y + 12.0);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let response =
                ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
            let selected = tab == open;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text)
            });
            claim_focus(ui, &response);
            let lit = lit(ui, &response);
            let painter = ui.painter();
            painter.galley(
                rect.min,
                label,
                if selected {
                    colour(palette::TEXT_TITLE)
                } else {
                    mix(palette::TEXT_MUTED, palette::TEXT, lit, 1.0)
                },
            );
            if selected || lit > 0.0 {
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.bottom() - 3.0),
                        egui::vec2(rect.width(), 3.0),
                    ),
                    0.0,
                    ink(palette::AMBER, if selected { 1.0 } else { 0.4 * lit }),
                );
            }
            if response.clicked() && !selected {
                choose_tab(tab);
            }
        }
    });
    let (rule, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rule, 0.0, colour(palette::DIVIDER));
    ui.add_space(18.0);
}

/// The ruleset, the presentation, the graphics and the sound, a tab at a time; the
/// controls are the controls page, which the caller draws under [`tabs`].
pub(super) fn options(
    ui: &mut Ui,
    shell: &mut Shell,
    view: &mercs_shell::shell::OptionsView,
    part: Part,
    notice: &Option<String>,
) {
    let Part::Body = part else {
        report_problem(ui);
        notice_text(ui, notice);
        return;
    };
    tabs(ui);
    match open_tab() {
        Tab::Gameplay => gameplay(ui, shell, view),
        Tab::Presentation => presentation(ui, shell, view),
        Tab::Graphics => graphics(
            ui,
            view.ruleset.presentation.hud == HudStyle::Enhanced,
            view.ruleset.presentation.mech_models == MechModels::Remade,
        ),
        Tab::Sound => super::sound_page::sound(ui, shell, view),
        Tab::About => about(ui),
        Tab::Controls => {}
    }
}

use mercs_shell::about::License;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AboutDetail {
    Team,
    Notice(License),
}

thread_local! {
    static DETAIL: std::cell::Cell<Option<AboutDetail>> = const {std::cell::Cell::new(None)};
    static RETURN_ROW: std::cell::Cell<Option<AboutDetail>> = const {std::cell::Cell::new(None)};
    static ALOPEX_TAPS: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

pub(crate) fn take_fox_request() -> bool {
    if ALOPEX_TAPS.get() < 7 {
        return false;
    }
    ALOPEX_TAPS.set(0);
    true
}

pub(crate) fn close_detail() -> bool {
    if open_tab() == Tab::About
        && let Some(detail) = DETAIL.take()
    {
        RETURN_ROW.set(Some(detail));
        return true;
    }
    false
}

pub(crate) fn open_detail(detail: AboutDetail) {
    ALOPEX_TAPS.set(0);
    DETAIL.set(Some(detail));
    RETURN_ROW.set(Some(detail));
}

/// Use the containing page's scroll area on desktop and touch.
pub(super) fn about(ui: &mut Ui) {
    use mercs_shell::about::*;
    ui.spacing_mut().item_spacing.y = 8.;
    let size = if ui::touch::kit::fitted(ui.ctx()) {
        18.
    } else {
        22.
    };
    let label = |s: &str| {
        egui::RichText::new(s)
            .size(size)
            .color(colour(palette::TEXT))
    };
    let heading = |s: &str| {
        egui::RichText::new(s)
            .size(size + 3.)
            .color(colour(palette::AMBER))
    };
    let link = |ui: &mut Ui, name: &str| {
        let r = ui::follow_focus(ui.add_sized(
            [ui.available_width(), 48.],
            egui::Button::new(label(name)).wrap(),
        ));
        if r.has_focus() {
            ui.painter().rect_stroke(
                r.rect.shrink(1.),
                3.,
                (2., colour(palette::AMBER)),
                egui::StrokeKind::Inside,
            );
        }
        r
    };
    if let Some(detail) = DETAIL.get() {
        let back = link(ui, "BACK TO ABOUT");
        if RETURN_ROW.take().is_some() {
            back.request_focus();
            back.scroll_to_me(Some(egui::Align::Min));
        }
        if back.clicked() {
            close_detail();
        }
        match detail {
            AboutDetail::Team => {
                ui.label(heading(TEAM));
                for name in NAMES {
                    ui.label(label(name));
                }
            }
            AboutDetail::Notice(license) => {
                let (name, body) = license.text();
                ui.label(heading(name));
                ui.add(
                    egui::Label::new(label(body).monospace().size(size - 1.))
                        .wrap()
                        .selectable(!ui::touch::kit::fitted(ui.ctx())),
                );
            }
        }
        let delta = ui.input(|i| {
            if i.key_pressed(egui::Key::PageDown) {
                -1.
            } else if i.key_pressed(egui::Key::PageUp) {
                1.
            } else {
                0.
            }
        });
        if delta != 0. {
            ui.scroll_with_delta(egui::vec2(0., delta * ui.clip_rect().height() * 0.82));
        }
        return;
    }
    ui.label(heading(&mercs_net::BUILD.replacen(
        "openmercs",
        "OPENMERCS",
        1,
    )));
    ui::about_credits(ui, label);
    if (0..2).any(|index| {
        ui.ctx().read_response(egui::Id::new(("about-alopex", index)))
            .is_some_and(|name| name.clicked())
    }) {
        ALOPEX_TAPS.set(ALOPEX_TAPS.get() + 1);
    }
    ui.label(label(RIGHTS));
    ui.label(label(ENGINE));
    ui.label(label(STATUS));
    ui.label(label(SCOPE));
    let row = |ui: &mut Ui, detail: AboutDetail, name: &str| {
        let open = link(ui, name);
        if RETURN_ROW.get() == Some(detail) {
            RETURN_ROW.set(None);
            open.request_focus();
            open.scroll_to_me(Some(egui::Align::Center));
        }
        if open.clicked() {
            open_detail(detail);
        }
    };
    row(ui, AboutDetail::Notice(License::Engine), VIEW_GPL);
    row(ui, AboutDetail::Team, TEAM);
    ui.label(heading("THIRD-PARTY LICENCES"));
    for (i, (name, _)) in LICENSES.iter().enumerate() {
        row(ui, AboutDetail::Notice(License::ThirdParty(i)), name);
    }
}

#[test]
fn about_name_takes_seven_clicks_or_taps_in_one_visit() {
    use winit::event::{Touch, TouchPhase, WindowEvent};
    for touch in [false, true] {
        let mut host = ui::UiHost::new();
        host.set_touch(touch);
        if touch {
            host.fit_touch_frame();
        }
        choose_tab(Tab::About);
        let frame = |host: &mut ui::UiHost| {
            host.run((960, 540), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, about);
                });
            });
        };
        frame(&mut host);
        frame(&mut host);
        for tap in 0..11 {
            if tap == 3 {
                choose_tab(Tab::Gameplay);
                choose_tab(Tab::About);
            }
            let id = egui::Id::new(("about-alopex", tap % 2));
            let pos = host.context().read_response(id).unwrap().rect.center();
            // Move between the two credits before pressing. Moving while
            // pressing would drag the containing scroll area.
            if !touch {
                host.push_events(vec![egui::Event::PointerMoved(pos)]);
                frame(&mut host);
            }
            for pressed in [true, false] {
                if touch {
                    let px = pos * host.scale();
                    host.window_event(&WindowEvent::Touch(Touch {
                        device_id: winit::event::DeviceId::dummy(),
                        phase: if pressed { TouchPhase::Started } else { TouchPhase::Ended },
                        location: winit::dpi::PhysicalPosition::new(px.x.into(), px.y.into()),
                        force: None,
                        id: 1,
                    }));
                } else {
                    host.push_events(vec![egui::Event::PointerButton {
                        pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
                    }]);
                }
                frame(&mut host);
                assert_eq!(take_fox_request(), !pressed && tap == 9, "tap {tap} touch={touch}");
            }
        }
        reset_tab();
    }
}

#[test]
fn about_details_return_to_their_own_row() {
    assert_eq!(TABS.last(), Some(&(Tab::About, "ABOUT")));
    choose_tab(Tab::About);
    for detail in [AboutDetail::Team, AboutDetail::Notice(License::Engine)]
        .into_iter()
        .chain(
            (0..mercs_shell::about::LICENSES.len())
                .map(|i| AboutDetail::Notice(License::ThirdParty(i))),
        )
    {
        open_detail(detail);
        assert!(close_detail());
        assert_eq!(RETURN_ROW.take(), Some(detail));
        assert!(!close_detail());
    }
    reset_tab();
    assert_eq!(open_tab(), Tab::Gameplay);
}

#[test]
fn about_touch_scroll_and_back_restore_the_gpl_button() {
    use winit::event::{Touch, TouchPhase, WindowEvent};
    let mut host = ui::UiHost::new();
    host.set_touch(true);
    host.fit_touch_frame();
    choose_tab(Tab::About);
    let gpl = AboutDetail::Notice(License::Engine);
    let frame = |host: &mut ui::UiHost| {
        let mut offset = 0.;
        host.run((960, 540), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.style_mut().interaction.selectable_labels = false;
                let area = egui::ScrollArea::vertical().show(ui, about);
                offset = area.state.offset.y;
                assert!(area.content_size.x <= area.inner_rect.width() + 1.);
            });
        });
        offset
    };
    let touch = |host: &mut ui::UiHost, phase, x: f32, y: f32| {
        host.window_event(&WindowEvent::Touch(Touch {
            device_id: winit::event::DeviceId::dummy(),
            phase,
            location: winit::dpi::PhysicalPosition::new(x.into(), y.into()),
            force: None,
            id: 1,
        }));
        frame(host)
    };
    RETURN_ROW.set(Some(gpl));
    frame(&mut host);
    frame(&mut host);
    let opener = host.context().memory(egui::Memory::focused).unwrap();
    let at = host.context().read_response(opener).unwrap().rect.center();
    touch(&mut host, TouchPhase::Started, at.x, at.y);
    touch(&mut host, TouchPhase::Ended, at.x, at.y);
    assert_eq!(DETAIL.get(), Some(gpl));
    frame(&mut host);
    frame(&mut host);
    touch(&mut host, TouchPhase::Started, 300., 380.);
    for step in 1..=8 {
        touch(&mut host, TouchPhase::Moved, 300., 380. - step as f32 * 20.);
    }
    assert!(touch(&mut host, TouchPhase::Ended, 300., 220.) > 60.);
    assert!(close_detail());
    frame(&mut host);
    assert_eq!(host.context().memory(egui::Memory::focused), Some(opener));
    reset_tab();
}

const PRESETS: [(Preset, &str); 3] = [
    (Preset::Classic, "CLASSIC"),
    (Preset::Enhanced, "ENHANCED"),
    (Preset::Custom, "CUSTOM"),
];

fn switches(ui: &mut Ui, shell: &mut Shell, rows: &[Switch<'_>]) {
    for &(text, on, set) in rows {
        if toggle(ui, text, on) {
            set(shell, !on);
        }
    }
}

/// The original's three levels (D6), as its options page names them.
const DIFFICULTIES: [(mercs_campaign::ruleset::Difficulty, &str); 3] = [
    (mercs_campaign::ruleset::Difficulty::Easy, "EASY"),
    (mercs_campaign::ruleset::Difficulty::Medium, "MEDIUM"),
    (mercs_campaign::ruleset::Difficulty::Hard, "HARD"),
];

/// **Gameplay**: the ruleset's preset, the difficulty, the armour scale, and
/// its switches in three groups.
pub(super) fn gameplay(ui: &mut Ui, shell: &mut Shell, view: &mercs_shell::shell::OptionsView) {
    if let Some(preset) = labelled_segments(ui, "Preset", &PRESETS, view.rules_preset) {
        shell.set_rules_preset(preset);
    }
    ui.add_space(10.0);
    let rules = view.ruleset.rules;
    // **The original's difficulty** (D6): the open career's level, or the
    // level a new career starts with. Not part of the preset: MEDIUM is both
    // columns', and Classic at HARD is still Classic.
    section(ui, "Difficulty");
    if let Some(level) = labelled_segments(ui, "Difficulty", &DIFFICULTIES, rules.difficulty) {
        shell.set_difficulty(level);
    }
    ui.add_space(10.0);
    if let Some(scale) = stepper(
        ui,
        "Armour and structure multiplier (Custom)",
        rules.durability_scale,
        0.5..=3.0,
        0.05,
    ) {
        shell.set_durability_scale(scale);
    }
    ui.add_space(8.0);
    section(ui, "Combat");
    switches(ui, shell, &[
        (
            "Legs survive one extra hit",
            rules.leg_loss == RuleLegLoss::HoldsOnce,
            &|s, on| {
                s.set_leg_loss(if on { RuleLegLoss::HoldsOnce } else { RuleLegLoss::PerHitDraw });
            },
        ),
        (
            "Armour facing follows torso",
            rules.armour_facing == ArmourFacing::Torso,
            &|s, on| {
                s.set_armour_facing(if on { ArmourFacing::Torso } else { ArmourFacing::Legs });
            },
        ),
        (
            "Converge fire at crosshair",
            rules.weapon_fire == WeaponFire::Converged,
            &|s, on| {
                s.set_weapon_fire(if on { WeaponFire::Converged } else { WeaponFire::AimDistance });
            },
        ),
        (
            "First-press reticle lock",
            rules.reticle_lock == ReticleLock::FirstPress,
            &|s, on| {
                s.set_reticle_lock(if on {
                    ReticleLock::FirstPress
                } else {
                    ReticleLock::AfterValidation
                });
            },
        ),
        (
            "Missile lock with any launcher",
            rules.missile_lock == MissileLock::AnyLauncher,
            &|s, on| {
                s.set_missile_lock(if on {
                    MissileLock::AnyLauncher
                } else {
                    MissileLock::SelectedWeapon
                });
            },
        ),
        (
            "Require line of sight for missile lock (except NARC)",
            rules.missile_sight == MissileSight::Required,
            &|s, on| {
                s.set_missile_sight(if on {
                    MissileSight::Required
                } else {
                    MissileSight::Ignored
                });
            },
        ),
        (
            "Missiles lead moving targets",
            rules.missile_lead == mercs_campaign::ruleset::MissileLead::Lead,
            &|s, on| {
                s.set_missile_lead(if on {
                    mercs_campaign::ruleset::MissileLead::Lead
                } else {
                    mercs_campaign::ruleset::MissileLead::Pursuit
                });
            },
        ),
        (
            "Full splash damage per launcher",
            rules.splash_crowd == mercs_campaign::ruleset::SplashCrowd::PerLauncher,
            &|s, on| {
                s.set_splash_crowd(if on {
                    mercs_campaign::ruleset::SplashCrowd::PerLauncher
                } else {
                    mercs_campaign::ruleset::SplashCrowd::Shared
                });
            },
        ),
    ]);
    ui.add_space(8.0);
    section(ui, "AI behaviour");
    switches(ui, shell, &[
        (
            "Aim improves while tracking",
            rules.ai_aim == AiAim::Closing,
            &|s, on| {
                s.set_ai_aim(if on { AiAim::Closing } else { AiAim::Fixed });
            },
        ),
        (
            "Hold fire behind cover",
            rules.ai_line_of_fire == AiLineOfFire::Required,
            &|s, on| {
                s.set_ai_line_of_fire(if on {
                    AiLineOfFire::Required
                } else {
                    AiLineOfFire::Ignored
                });
            },
        ),
        (
            "Avoid burning wrecks",
            rules.wreck_clearance == WreckClearance::KeepClear,
            &|s, on| {
                s.set_wreck_clearance(if on {
                    WreckClearance::KeepClear
                } else {
                    WreckClearance::Ignored
                });
            },
        ),
        (
            "Aircraft pass safely overhead",
            rules.flyer_contact == FlyerContact::GivesWay,
            &|s, on| {
                s.set_flyer_contact(if on {
                    FlyerContact::GivesWay
                } else {
                    FlyerContact::Collides
                });
            },
        ),
    ]);
    ui.add_space(8.0);
    section(ui, "Terrain");
    switches(ui, shell, &[(
        "Uneven terrain",
        rules.ground_relief == GroundRelief::Detailed,
        &|s, on| {
            s.set_ground_relief(if on { GroundRelief::Detailed } else { GroundRelief::Flat });
        },
    )]);
    if rules.ground_relief == GroundRelief::Detailed
        && let Some(strength) = stepper(ui, "Ground detail strength", rules.ground_relief_strength, 0.0..=40.0, 0.5)
    {
        shell.set_ground_relief_strength(strength);
    }
    ui.add_space(8.0);
    section(ui, "Sound");
    switches(ui, shell, &[(
        "Soft stereo panning",
        rules.sound_pan == SoundPan::Soft,
        &|s, on| {
            s.set_sound_pan(if on { SoundPan::Soft } else { SoundPan::HardOver });
        },
    )]);
    ui.add_space(6.0);
    note(
        ui,
        "Environment overrides make flight rules Custom.",
    );
}

/// **Presentation**: the preset, then the Mechs' switches and the
/// picture's. The texture filter is this machine's now, on Graphics; the
/// group still records it, and the presets still set it, for an older save.
pub(super) fn presentation(ui: &mut Ui, shell: &mut Shell, view: &mercs_shell::shell::OptionsView) {
    if let Some(preset) = labelled_segments(ui, "Preset", &PRESETS, view.presentation_preset) {
        shell.set_presentation_preset(preset);
    }
    // Round twelve (ADR 0173): Classic's look draws no remade world, so
    // over rules that raise the city roofs' tiers they stand unseen.
    if crate::dressing::classic_look(&view.ruleset.presentation)
        && view.ruleset.rules.roof_tiers == mercs_campaign::ruleset::RoofTiers::Raised
    {
        ui.add_space(6.0);
        note(
            ui,
            "Raised roofs in BET1–5 are solid but invisible in Classic view. Use Enhanced visuals or Classic gameplay.",
        );
    }
    ui.add_space(10.0);
    let p = view.ruleset.presentation;
    section(ui, "Mechs");
    switches(ui, shell, &[
        (
            "Remade Mech models",
            p.mech_models == MechModels::Remade,
            &|s, on| {
                s.set_mech_models(if on { MechModels::Remade } else { MechModels::Archive });
            },
        ),
        (
            "Darken damaged sections",
            p.damage_shade == DamageShade::Graded,
            &|s, on| {
                s.set_damage_shade(if on { DamageShade::Graded } else { DamageShade::MapsOwn });
            },
        ),
        (
            "Explosions face the camera",
            p.death_card == DeathCard::FacesCamera,
            &|s, on| {
                s.set_death_card(if on { DeathCard::FacesCamera } else { DeathCard::Fixed });
            },
        ),
    ]);
    ui.add_space(6.0);
    note(
        ui,
        "Missing models and software rendering use original Mechs.",
    );
    ui.add_space(8.0);
    section(ui, "Picture");
    switches(ui, shell, &[
        (
            "Smooth palette fades",
            p.fades == Fades::Analytic,
            &|s, on| {
                s.set_fades(if on { Fades::Analytic } else { Fades::Lookup });
            },
        ),
        ("8-bit colours", p.eight_bit_look, &|s, on| {
            s.set_eight_bit_look(on);
        }),
        (
            "Hide effects behind scenery",
            p.effect_depth == EffectDepth::Sorted,
            &|s, on| {
                s.set_effect_depth(if on { EffectDepth::Sorted } else { EffectDepth::InFront });
            },
        ),
        (
            "Remove sprite corner dots",
            p.corner_marks == CornerMarks::Cleared,
            &|s, on| {
                s.set_corner_marks(if on { CornerMarks::Cleared } else { CornerMarks::Kept });
            },
        ),
        (
            "Centre the reticle when aiming",
            p.view_pitch == ViewPitch::Centred,
            &|s, on| {
                s.set_view_pitch(if on { ViewPitch::Centred } else { ViewPitch::Level });
            },
        ),
        (
            "Enhanced HUD and cockpit displays",
            p.hud == HudStyle::Enhanced,
            &|s, on| {
                s.set_hud(if on { HudStyle::Enhanced } else { HudStyle::Original });
            },
        ),
        (
            "Preserve triangles at screen edges",
            p.world_fan == WorldFan::Faces,
            &|s, on| {
                s.set_world_fan(if on { WorldFan::Faces } else { WorldFan::Original });
            },
        ),
        (
            "Fade blast lighting with distance",
            p.light_law == LightLaw::Falloff,
            &|s, on| {
                s.set_light_law(if on { LightLaw::Falloff } else { LightLaw::Box });
            },
        ),
        (
            "Classic smoke and fire sprites",
            p.effect_cards == EffectCards::Recovered,
            &|s, on| {
                s.set_effect_cards(if on { EffectCards::Recovered } else { EffectCards::Omitted });
            },
        ),
        (
            "Modern sky and clouds",
            p.sky == mercs_campaign::ruleset::SkyStyle::Modern,
            &|s, on| {
                use mercs_campaign::ruleset::SkyStyle;
                s.set_sky(if on { SkyStyle::Modern } else { SkyStyle::Original });
            },
        ),
        (
            "Modern precipitation",
            p.falls == mercs_campaign::ruleset::Falls::Modern,
            &|s, on| {
                use mercs_campaign::ruleset::Falls;
                s.set_falls(if on { Falls::Modern } else { Falls::Recovered });
            },
        ),
    ]);
    // **Lightning's flashes** (W8, the owner's Q11): a comfort row beside
    // the falls', kept with this machine's settings in graphics.json.
    {
        use crate::graphics_settings as g;
        if let Some(v) = choice_row(
            ui,
            "Lightning flashes",
            &[(true, "ON"), (false, "OFF")],
            g::current().lightning,
            g::lever(g::LIGHTNING_LEVER).map(|v| format!("{}={v}", g::LIGHTNING_LEVER)),
        ) && let Err(error) = g::change(move |s| s.lightning = v)
        {
            eprintln!("graphics: {error}");
        }
    }
    // **The motion telemetry** (ADR 0202, item 12): a UDP packet a frame
    // for a motion rig, kept with this machine's settings in graphics.json.
    {
        use crate::graphics_settings::{self as g, TelemetryOutput};
        ui.add_space(8.0);
        section(ui, "Motion rig");
        if let Some(v) = choice_row(
            ui,
            "Local telemetry (UDP 47160)",
            &[
                (TelemetryOutput::Off, "OFF"),
                (TelemetryOutput::SimHub, "SIMHUB"),
                (TelemetryOutput::OpenMercs, "OPENMERCS"),
            ],
            g::current().telemetry,
            g::lever(crate::telemetry::LEVER).map(|v| format!("{}={v}", crate::telemetry::LEVER)),
        ) && let Err(error) = g::change(move |s| s.telemetry = v)
        {
            eprintln!("graphics: {error}");
        }
        ui.add_space(6.0);
        note(
            ui,
            "Select SimHub or the OpenMercs format. Starts next flight.",
        );
    }
    ui.add_space(6.0);
    note(
        ui,
        "Changes apply next flight. Environment overrides take priority.",
    );
}

thread_local! {
    /// The Graphics tab's own tab (`settings_rows::PageTab`).
    static GRAPHICS_TAB: std::cell::Cell<crate::settings_rows::PageTab> =
        const { std::cell::Cell::new(crate::settings_rows::PageTab::Display) };
}

/// The Graphics tab's own tab open now.
pub(super) fn open_graphics_tab() -> crate::settings_rows::PageTab {
    GRAPHICS_TAB.with(std::cell::Cell::get)
}

/// Open one of the Graphics tab's own tabs, as its name on the strip does.
pub(crate) fn show_graphics_tab(tab: crate::settings_rows::PageTab) {
    GRAPHICS_TAB.with(|t| t.set(tab));
}

/// A settings row's height on the Graphics page, and the gap under it.
const SETTING_HEIGHT: f32 = 40.0;
const SETTING_GAP: f32 = 3.0;
/// The explanation strip's height: four lines of the small body text.
const STRIP_HEIGHT: f32 = 92.0;

/// **Graphics**: this machine's, in `graphics.json` beside the saves
/// (`graphics_settings`), as tabs of one-line rows with the pointed row's
/// explanation in one strip under them (`settings_rows`; the owner's
/// overhaul of 2026-11-11, after a page that was one long column of rows
/// between paragraphs, with labels that ran under their choices). A row
/// whose lever is set says so, and the lever decides while it is.
/// `enhanced`: the career's HUD is the Enhanced one, which the field of
/// view's hint at the narrow end wants (ADR 0153). `remade_cockpit`: the
/// career draws the remade Mechs, and so their cockpit and its displays;
/// without them the displays' refresh and the lights' reach have nothing
/// to change and their rows are greyed (ADRs 0188, 0190).
pub(super) fn graphics(ui: &mut Ui, enhanced: bool, remade_cockpit: bool) {
    use crate::graphics_settings as g;
    use crate::settings_rows::{self as rows, Entry, Id, PageTab};
    let settings = g::current();
    let scene = rows::Scene {
        remade_cockpit,
        // A career decides the look, and this page is the machine's: a
        // row Classic leaves alone says so in its explanation.
        classic_look: false,
        shipped: crate::hardware::compression::shipped_root().is_some(),
        frame: (crate::frame_width(), crate::frame_height()),
    };
    let open = GRAPHICS_TAB.with(std::cell::Cell::get);
    // **On the touch page** (board 4) the page draws the Graphics pages'
    // strip and the explanation's panel; the rows are its (`touch_rows`).
    let touch = super::shell_touch::touch_rows(ui.ctx());
    if !touch && let Some(tab) = subtabs(ui, open) {
        show_graphics_tab(tab);
    }
    ui.add_space(if touch { 0.0 } else { 10.0 });
    let mut edit: Option<rows::Edit> = None;
    let mut pointed: Option<Id> = None;
    let (left, right) = (ui.max_rect().left(), ui.max_rect().right());
    for entry in open.entries() {
        let id = match entry {
            Entry::Heading(text) => {
                ui.add_space(6.0);
                section(ui, text);
                continue;
            }
            Entry::Row(id) => *id,
        };
        let top = ui.cursor().top();
        if touch {
            super::shell_touch::next_row_sub(
                ui.ctx(),
                rows::greyed(id, &scene)
                    .map(|why| (why.to_owned(), true))
                    .or_else(|| rows::lever(id).map(|lever| (lever, false))),
            );
        }
        let row = |ui: &mut Ui| settings_row(ui, id, &settings, &scene);
        let change = if rows::greyed(id, &scene).is_some() {
            ui.add_enabled_ui(false, row).inner
        } else {
            row(ui)
        };
        let rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(right, ui.cursor().top()),
        );
        let pointed_here = if touch {
            super::shell_touch::explained_in(ui.ctx(), rect)
        } else {
            hot(ui, rect)
        };
        if pointed_here {
            pointed = Some(id);
        }
        if let Some(change) = change
            && let Some(made) = rows::edit(id, change, &settings, &scene)
        {
            edit = Some(made);
        }
        // **The hint at the narrow end** (ADR 0153, the owner's): under
        // the Enhanced HUD with the next flight starting Active, a field
        // at 45 or below cuts the dash's displays; the Quiet cockpit
        // carries them on the HUD. A suggestion only.
        // **The software renderer is not Classic** (the owner, checklist
        // 18: "I would almost suggest having a warning when selecting the
        // software renderer"; ADR 0196): said under its row while it is
        // chosen.
        if id == Id::Renderer && settings.renderer == g::Renderer::Software {
            ui.label(
                RichText::new(SOFTWARE_WARNING)
                    .font(ui::font_id(&type_ramp::LIST_SUB))
                    .color(colour(palette::AMBER_BRIGHT)),
            );
            ui.add_space(4.0);
        }
        if id == Id::FieldOfView
            && g::dash_hint(g::field_of_view_degrees(), enhanced, g::cockpit_mode_at_start(), true)
        {
            ui.label(
                RichText::new(DASH_HINT)
                    .font(ui::font_id(&type_ramp::LIST_SUB))
                    .color(colour(palette::AMBER_BRIGHT)),
            );
            ui.add_space(4.0);
        }
    }
    // **The strip**: the pointed or focused row's explanation, and the
    // tab's own words while none is.
    let words = match pointed {
        Some(Id::WorldRenderer) if settings.inherits_the_stage() => format!(
            "{} Saved CPU setting retained. Choose GPU to switch.",
            rows::strip(Id::WorldRenderer, &scene)
        ),
        Some(id) => rows::strip(id, &scene),
        // **What the choices take of the video memory** (ADR 0191), on
        // the tab whose rows change it.
        None if open == PageTab::Quality => {
            let memory = settings.video_memory(scene.shipped, crate::hardware::compression::chosen());
            format!(
                "{} About {} MiB before Mechs, cockpit and scenery. Textures up to {} MiB, shadows {} MiB, frame {} MiB.",
                open.about(),
                memory.total_mib(),
                g::mib(memory.textures),
                g::mib(memory.shadows),
                g::mib(memory.frame),
            )
        }
        None => open.about().to_owned(),
    };
    if touch {
        let title = pointed.map_or(open.name(), rows::label);
        super::shell_touch::explain(ui.ctx(), title, words);
        if let Some(edit) = edit
            && let Err(error) = g::change(edit)
        {
            eprintln!("graphics: {error}");
        }
        return;
    }
    ui.add_space(8.0);
    let (rule, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rule, 0.0, colour(palette::DIVIDER));
    ui.add_space(8.0);
    let (strip, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), STRIP_HEIGHT),
        egui::Sense::hover(),
    );
    let explanation = ui.painter().layout(
        words,
        ui::font_id(&type_ramp::BODY_SMALL),
        colour(palette::TEXT_BODY),
        strip.width(),
    );
    ui.painter()
        .with_clip_rect(strip)
        .galley(strip.min, explanation, colour(palette::TEXT_BODY));
    if let Some(edit) = edit
        && let Err(error) = g::change(edit)
    {
        eprintln!("graphics: {error}");
    }
}

/// Whether a row is the one pointed at: the pointer is over it, or the
/// control holding the focus stands in it.
fn hot(ui: &Ui, row: egui::Rect) -> bool {
    ui.rect_contains_pointer(row)
        || ui
            .memory(egui::Memory::focused)
            .and_then(|id| ui.ctx().read_response(id))
            .is_some_and(|focused| row.contains(focused.rect.center()))
}

/// **The Graphics tab's own tabs**, under the page's: each name a glass
/// cell, the open one amber. Answers the tab pressed.
fn subtabs(
    ui: &mut Ui,
    open: crate::settings_rows::PageTab,
) -> Option<crate::settings_rows::PageTab> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for tab in crate::settings_rows::PageTab::ALL {
            let text = tab.name();
            let label = tracked(ui.painter(), text, 15.0, 0.12, true);
            let size = egui::vec2((label.size().x + 36.0).max(96.0), 36.0);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let response =
                ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
            let selected = tab == open;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text)
            });
            claim_focus(ui, &response);
            let lit = lit(ui, &response);
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.82 + 0.18 * lit));
            } else {
                paint_glass(painter, rect, lit, palette::AMBER_DIM);
            }
            painter.galley(
                rect.center() - label.size() * 0.5,
                label,
                if selected {
                    colour(palette::ON_AMBER)
                } else {
                    mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
                },
            );
            if response.clicked() && !selected {
                chosen = Some(tab);
            }
        }
    });
    chosen
}

/// **One settings row of the Graphics page** (`settings_rows`): its label
/// and what it shows now, as choices, a track or a stepped figure; answers
/// what the player did to it. A lever over it is tagged on the row, and
/// the strip names it.
fn settings_row(
    ui: &mut Ui,
    id: crate::settings_rows::Id,
    settings: &crate::graphics_settings::Graphics,
    scene: &crate::settings_rows::Scene,
) -> Option<crate::settings_rows::Change> {
    use crate::settings_rows::{self as rows, Change, Control};
    let label = rows::label(id);
    let lever = rows::lever(id).map(|_| "LEVER".to_owned());
    match rows::control(id, settings, scene) {
        Control::Choices { labels, at } => {
            compact_choices(ui, label, &labels, at, lever.as_deref()).map(Change::Choose)
        }
        Control::Track {
            low,
            high,
            mark,
            value,
            words,
        } => stepper_with(
            ui,
            label,
            f32::from(value),
            f32::from(low)..=f32::from(high),
            1.0,
            &words,
            Some(f32::from(mark)),
            lever,
            SETTING_HEIGHT,
        )
        .map(|v| Change::Number(v.round().clamp(f32::from(low), f32::from(high)) as u8)),
        Control::Steps { .. } => resolution_row(ui, settings.resolution, lever, SETTING_HEIGHT).map(|next| {
            let larger = u64::from(next.0) * u64::from(next.1)
                > u64::from(settings.resolution.0) * u64::from(settings.resolution.1);
            Change::Step(if larger { 1 } else { -1 })
        }),
    }
}

/// **A row of choices that never reaches its label**: the label on the
/// left, each choice a cell at the right no wider than its word needs, the
/// one in effect amber; where even those would not fit beside the label,
/// the one in effect between two arrows. A lever's tag stands after the
/// label. Answers the index of the choice pressed.
fn compact_choices(
    ui: &mut Ui,
    text: &str,
    choices: &[String],
    at: Option<usize>,
    tag: Option<&str>,
) -> Option<usize> {
    if super::shell_touch::touch_rows(ui.ctx()) {
        let labels: Vec<&str> = choices.iter().map(String::as_str).collect();
        return super::shell_touch::choice_cells(ui, text, &labels, at);
    }
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, SETTING_HEIGHT), egui::Sense::hover());
    paint_glass(ui.painter(), rect, 0.0, palette::AMBER_DIM);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        ui::font_id(&type_ramp::BODY),
        colour(palette::TEXT),
    );
    let mut label_right = rect.left() + 24.0 + galley.size().x;
    ui.painter().galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y * 0.5),
        galley,
        colour(palette::TEXT),
    );
    if let Some(tag) = tag {
        let galley = tracked(ui.painter(), tag, 11.0, 0.14, false);
        ui.painter().galley(
            egui::pos2(label_right + 10.0, rect.center().y - galley.size().y * 0.5),
            galley.clone(),
            colour(palette::AMBER_BRIGHT),
        );
        label_right += 10.0 + galley.size().x;
    }
    let height = SETTING_HEIGHT - 12.0;
    let cy = rect.center().y;
    let edge = rect.right() - 12.0;
    let galleys: Vec<_> = choices
        .iter()
        .map(|label| tracked(ui.painter(), label, 14.0, 0.1, true))
        .collect();
    let wide = |galley: &std::sync::Arc<egui::Galley>| (galley.size().x + 30.0).max(72.0);
    let total: f32 = galleys.iter().map(|g| wide(g) + 4.0).sum();
    let mut chosen = None;
    if total <= edge - label_right - 18.0 {
        let mut x = edge;
        for (index, galley) in galleys.into_iter().enumerate().rev() {
            let w = wide(&galley);
            let cell = egui::Rect::from_min_size(
                egui::pos2(x - w, cy - height * 0.5),
                egui::vec2(w, height),
            );
            x -= w + 4.0;
            let label = choices[index].as_str();
            let response = ui
                .interact(cell, ui.id().with((text, label)), egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let response = ui::follow_focus(response);
            let selected = Some(index) == at;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
            });
            claim_focus(ui, &response);
            let lit = lit(ui, &response);
            let painter = ui.painter();
            if selected {
                painter.rect_filled(cell, 0.0, ink(palette::AMBER, 0.82 + 0.18 * lit));
            } else {
                paint_glass(painter, cell, lit, palette::AMBER_DIM);
            }
            painter.galley(
                cell.center() - galley.size() * 0.5,
                galley,
                if selected {
                    colour(palette::ON_AMBER)
                } else {
                    mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
                },
            );
            if response.clicked() && !selected {
                chosen = Some(index);
            }
        }
    } else {
        // Too many for the row: the one in effect between two arrows.
        let figure = tracked(
            ui.painter(),
            at.map_or("CUSTOM", |at| choices[at].as_str()),
            15.0,
            0.08,
            true,
        );
        let figure_x = edge - 30.0 - figure.size().x;
        let arrow = |ui: &Ui, x: f32, towards: f32, id: &str, to: Option<usize>| -> Option<usize> {
            let area = egui::Rect::from_center_size(egui::pos2(x, cy), egui::vec2(26.0, height));
            let response = ui::follow_focus(
                ui.interact(area, ui.id().with((text, id)), egui::Sense::click()),
            );
            let fill = if to.is_none() {
                ink(palette::TEXT_MUTED, 0.35)
            } else if response.hovered() || response.has_focus() {
                colour(palette::AMBER_BRIGHT)
            } else {
                colour(palette::AMBER_DIM)
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - 5.0 * towards, cy - 7.0),
                    egui::pos2(x - 5.0 * towards, cy + 7.0),
                    egui::pos2(x + 5.0 * towards, cy),
                ],
                fill,
                egui::Stroke::NONE,
            ));
            to.filter(|_| response.clicked())
        };
        let last = choices.len() - 1;
        let lower = match at {
            Some(0) => None,
            Some(at) => Some(at - 1),
            None => Some(0),
        };
        let higher = match at {
            Some(at) if at >= last => None,
            Some(at) => Some(at + 1),
            None => Some(last),
        };
        chosen = arrow(ui, figure_x - 18.0, -1.0, "lower", lower)
            .or_else(|| arrow(ui, edge - 12.0, 1.0, "higher", higher));
        ui.painter().galley(
            egui::pos2(figure_x, cy - figure.size().y * 0.5),
            figure,
            colour(palette::AMBER),
        );
    }
    ui.add_space(SETTING_GAP);
    chosen
}

/// A row with a label and a choice of a few at its right; a lever set over
/// it is named on the row, in amber, before the choices.
pub(super) fn choice_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    text: &str,
    choices: &[(T, &str)],
    value: T,
    lever: Option<String>,
) -> Option<T> {
    if super::shell_touch::touch_rows(ui.ctx()) {
        super::shell_touch::next_row_sub(ui.ctx(), lever.map(|lever| (lever, false)));
        let labels: Vec<&str> = choices.iter().map(|(_, label)| *label).collect();
        let at = choices.iter().position(|(choice, _)| *choice == value);
        return super::shell_touch::choice_cells(ui, text, &labels, at)
            .map(|index| choices[index].0)
            .filter(|chosen| *chosen != value);
    }
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::hover());
    paint_glass(ui.painter(), rect, 0.0, palette::AMBER_DIM);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        ui::font_id(&type_ramp::BODY),
        colour(palette::TEXT),
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y * 0.5),
        galley,
        colour(palette::TEXT),
    );
    let mut chosen = None;
    let mut x = rect.right() - 18.0;
    let height = ROW_HEIGHT - 16.0;
    for (choice, label) in choices.iter().rev() {
        let galley = tracked(ui.painter(), label, 14.0, 0.1, true);
        let w = (galley.size().x + 36.0).max(116.0);
        let cell = egui::Rect::from_min_size(
            egui::pos2(x - w, rect.center().y - height * 0.5),
            egui::vec2(w, height),
        );
        x -= w + 4.0;
        let response = ui
            .interact(cell, ui.id().with((text, *label)), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let response = ui::follow_focus(response);
        let selected = *choice == value;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, *label)
        });
        claim_focus(ui, &response);
        let lit = lit(ui, &response);
        let painter = ui.painter();
        if selected {
            painter.rect_filled(cell, 0.0, ink(palette::AMBER, 0.82 + 0.18 * lit));
        } else {
            paint_glass(painter, cell, lit, palette::AMBER_DIM);
        }
        painter.galley(
            cell.center() - galley.size() * 0.5,
            galley,
            if selected {
                colour(palette::ON_AMBER)
            } else {
                mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
            },
        );
        if response.clicked() && !selected {
            chosen = Some(*choice);
        }
    }
    if let Some(lever) = lever {
        badge(ui, &lever, x - 8.0, rect.center().y);
    }
    ui.add_space(4.0);
    chosen
}

/// **The resolution `by` steps from `value`** through
/// [`crate::graphics_settings::RESOLUTIONS`]; a size set by hand in the file
/// steps to its neighbour.
fn resolution_neighbour(value: (u32, u32), by: i32) -> Option<(u32, u32)> {
    use crate::graphics_settings::RESOLUTIONS;
    let index = match RESOLUTIONS.iter().position(|r| *r == value) {
        Some(i) => i as i32 + by,
        None => RESOLUTIONS
            .iter()
            .position(|r| r.0 * r.1 >= value.0 * value.1)
            .map_or(RESOLUTIONS.len() as i32 - 1, |i| i as i32 - i32::from(by < 0)),
    };
    usize::try_from(index)
        .ok()
        .and_then(|i| RESOLUTIONS.get(i).copied())
}

/// The resolution: the frame's size between arrows that step through
/// [`crate::graphics_settings::RESOLUTIONS`], or left and right while the row
/// has the focus.
fn resolution_row(
    ui: &mut Ui,
    value: (u32, u32),
    lever: Option<String>,
    row: f32,
) -> Option<(u32, u32)> {
    let figure = format!("{} \u{00d7} {}", value.0, value.1);
    let step = |by: i32| resolution_neighbour(value, by);
    if super::shell_touch::touch_rows(ui.ctx()) {
        super::shell_touch::next_row_sub(ui.ctx(), lever.map(|lever| (lever, false)));
        return super::shell_touch::step_row(
            ui,
            "Resolution",
            &figure,
            step(-1).is_some(),
            step(1).is_some(),
        )
        .and_then(|by| step(i32::from(by)));
    }
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::click());
    let response = ui::follow_focus(response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &figure));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let mut next = None;
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if left {
            next = step(-1);
        } else if right {
            next = step(1);
        }
    }
    let painter = ui.painter();
    paint_glass(painter, rect, lit, palette::AMBER_DIM);
    let label = painter.layout_no_wrap(
        "Resolution".to_owned(),
        ui::font_id(&type_ramp::BODY),
        colour(palette::TEXT),
    );
    painter.galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - label.size().y * 0.5),
        label,
        mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0),
    );
    let figure = tracked(painter, &figure, 18.0, 0.06, true);
    let right = rect.right() - 24.0;
    let figure_x = right - 30.0 - figure.size().x;
    let cy = rect.center().y;
    let arrow = |ui: &Ui, x: f32, towards: f32, id: &str, enabled: bool| -> bool {
        let area = egui::Rect::from_center_size(egui::pos2(x, cy), egui::vec2(26.0, row - 8.0));
        let response = ui.interact(area, ui.id().with(("resolution", id)), egui::Sense::click());
        let hot = response.hovered() && enabled;
        let fill = if !enabled {
            ink(palette::TEXT_MUTED, 0.35)
        } else if hot {
            colour(palette::AMBER_BRIGHT)
        } else {
            colour(palette::AMBER_DIM)
        };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(x - 5.0 * towards, cy - 7.0),
                egui::pos2(x - 5.0 * towards, cy + 7.0),
                egui::pos2(x + 5.0 * towards, cy),
            ],
            fill,
            egui::Stroke::NONE,
        ));
        enabled && response.clicked()
    };
    let lower = step(-1);
    let higher = step(1);
    painter.galley(
        egui::pos2(figure_x, cy - figure.size().y * 0.5),
        figure,
        colour(palette::AMBER),
    );
    let figure_left = figure_x;
    if arrow(ui, figure_left - 18.0, -1.0, "lower", lower.is_some()) {
        next = lower;
    }
    if arrow(ui, right - 12.0, 1.0, "higher", higher.is_some()) {
        next = higher;
    }
    if let Some(lever) = lever {
        badge(ui, &lever, figure_left - 40.0, cy);
    }
    ui.add_space(4.0);
    next.filter(|v| *v != value)
}

/// A lever's name on a row, ending at `right`: it decides the row while set.
fn badge(ui: &Ui, text: &str, right: f32, cy: f32) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        ui::font_id(&type_ramp::LIST_SUB),
        colour(palette::AMBER_BRIGHT),
    );
    let rect = egui::Rect::from_min_size(
        egui::pos2(right - galley.size().x - 16.0, cy - galley.size().y * 0.5 - 4.0),
        egui::vec2(galley.size().x + 16.0, galley.size().y + 8.0),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.12));
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, ink(palette::AMBER_DIM, 1.0)),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + egui::vec2(8.0, 4.0), galley, colour(palette::AMBER_BRIGHT));
}

// -------------------------------------------------------------- the controls

/// What a page button is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// The page's action: amber, with a chevron.
    Primary,
    Secondary,
    /// A delete.
    Danger,
}

/// A page button, sized to its label; answers whether it was pressed.
pub(super) fn action(ui: &mut Ui, text: &str, kind: Kind) -> bool {
    if ui::touch::kit::fitted(ui.ctx()) {
        return touch_action(ui, text, kind);
    }
    let label = tracked(ui.painter(), text, 18.0, 0.10, true);
    let chevron = if kind == Kind::Primary { 26.0 } else { 0.0 };
    let size = egui::vec2(label.size().x + 2.0 * 24.0 + chevron, BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let (accent, rest, bright) = match kind {
        Kind::Primary => (palette::AMBER, palette::AMBER, palette::AMBER_BRIGHT),
        Kind::Secondary => (palette::AMBER_DIM, palette::TEXT, palette::TEXT_TITLE),
        Kind::Danger => (palette::DANGER, palette::MONEY_NEG, palette::TEXT_TITLE),
    };
    let painter = ui.painter();
    paint_glass(painter, rect, lit, accent);
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, 0.0, ink(accent, 0.35));
    }
    painter.galley(
        egui::pos2(
            rect.left() + 24.0 + 6.0 * lit,
            rect.center().y - label.size().y * 0.5,
        ),
        label,
        mix(rest, bright, lit, 1.0),
    );
    if kind == Kind::Primary {
        chevron_at(painter, rect.right() - 22.0 + 4.0 * lit, rect.center().y, ink(accent, 0.6 + 0.4 * lit));
    }
    response.clicked()
}

/// **A page button on the touch frame**: the kit's (glass 48 high, BACK
/// and the like at least 120 wide; the primary 56 high; danger outlined),
/// pressed from touch-down.
fn touch_action(ui: &mut Ui, text: &str, kind: Kind) -> bool {
    use ui::touch::kit;
    let kit_kind = match kind {
        Kind::Primary => kit::Kind::Primary,
        Kind::Secondary => kit::Kind::Glass,
        Kind::Danger => kit::Kind::Danger,
    };
    let mut width = kit::button_width(ui.painter(), text, kit_kind);
    if kind == Kind::Secondary {
        width = width.max(kit::BACK_WIDTH);
    }
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, kit_kind.height()), egui::Sense::click());
    let response = ui::follow_focus(response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    claim_focus(ui, &response);
    let state = if response.is_pointer_button_down_on() {
        kit::State::Pressed
    } else {
        kit::State::Rest
    };
    kit::paint_button(ui.painter(), rect, text, kit_kind, state);
    response.clicked()
}

/// A labelled one-line text field; the response is the text edit's.
pub(super) fn field(ui: &mut Ui, label: &str, text: &mut String, hint: &str) -> egui::Response {
    text_field(ui, label, text, hint, false)
}

/// [`field`] with its text drawn as dots (a password).
pub(super) fn secret_field(ui: &mut Ui, label: &str, text: &mut String, hint: &str) -> egui::Response {
    text_field(ui, label, text, hint, true)
}

fn text_field(ui: &mut Ui, label: &str, text: &mut String, hint: &str, secret: bool) -> egui::Response {
    if ui::touch::kit::fitted(ui.ctx()) {
        return touch_field(
            ui,
            label,
            text,
            hint,
            secret,
            ui.available_width().min(FIELD_WIDTH),
        );
    }
    section(ui, label);
    let width = ui.available_width().min(FIELD_WIDTH);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT + 2.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(96));
    let font = egui::FontId::new(22.0, egui::FontFamily::Name("condensed-700".into()));
    let inner = rect.shrink2(egui::vec2(20.0, 0.0));
    let response = ui.put(
        inner,
        egui::TextEdit::singleline(text)
            .frame(false)
            .font(font)
            .text_color(colour(palette::TEXT_TITLE))
            .hint_text(RichText::new(hint).color(colour(palette::TEXT_MUTED)))
            .desired_width(inner.width())
            .vertical_align(Align::Center)
            .password(secret),
    );
    let response = ui::follow_focus(response);
    claim_focus(ui, &response);
    crate::osk::offer(ui.ctx(), &response, label, text, secret);
    let focused = response.has_focus();
    let lit = lit(ui, &response);
    // The edge, the accent bar and the underline, around the text.
    let painter = ui.painter();
    let under = rect;
    painter.rect_stroke(
        under,
        0.0,
        egui::Stroke::new(1.0, ink(palette::STROKE_CONTROL, 1.0)),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(under.min, egui::vec2(2.0 + 4.0 * lit, under.height())),
        0.0,
        mix(palette::AMBER_DIM, palette::AMBER_BRIGHT, lit, 1.0),
    );
    let underline = if focused { 1.0 } else { lit * 0.6 };
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(under.left(), under.bottom() - 2.0),
            egui::vec2(under.width() * underline, 2.0),
        ),
        0.0,
        ink(palette::AMBER, 1.0),
    );
    response
}

/// **A choice of a few with its row's name**: the desktop's [`segments`]
/// (which shows no name), or on the touch page a row of cells under it.
fn labelled_segments<T: Copy + PartialEq>(
    ui: &mut Ui,
    label: &str,
    choices: &[(T, &str)],
    value: T,
) -> Option<T> {
    if super::shell_touch::touch_rows(ui.ctx()) {
        let labels: Vec<&str> = choices.iter().map(|(_, text)| *text).collect();
        let at = choices.iter().position(|(choice, _)| *choice == value);
        return super::shell_touch::choice_cells(ui, label, &labels, at)
            .map(|index| choices[index].0)
            .filter(|chosen| *chosen != value);
    }
    segments(ui, choices, value)
}

/// A choice of one among a few, side by side; answers the one pressed.
pub(super) fn segments<T: Copy + PartialEq>(
    ui: &mut Ui,
    choices: &[(T, &str)],
    value: T,
) -> Option<T> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (choice, text) in choices {
            let label = tracked(ui.painter(), text, 16.0, 0.12, true);
            let size = egui::vec2(
                (label.size().x + 48.0).max(150.0),
                if ui::touch::kit::fitted(ui.ctx()) {
                    48.0
                } else {
                    ROW_HEIGHT - 2.0
                },
            );
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let response =
                ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
            let selected = *choice == value;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, *text)
            });
            claim_focus(ui, &response);
            let lit = lit(ui, &response);
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.82 + 0.18 * lit));
            } else {
                paint_glass(painter, rect, lit, palette::AMBER_DIM);
            }
            let ink_of = if selected {
                colour(palette::ON_AMBER)
            } else {
                mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
            };
            painter.galley(
                rect.center() - label.size() * 0.5,
                label,
                ink_of,
            );
            if response.clicked() && !selected {
                chosen = Some(*choice);
            }
        }
    });
    chosen
}

/// A switch across the page's width; answers whether it was pressed, and
/// the caller flips it.
pub(super) fn toggle(ui: &mut Ui, text: &str, on: bool) -> bool {
    if super::shell_touch::touch_rows(ui.ctx()) {
        return super::shell_touch::switch_row(ui, text, on);
    }
    let width = ui.available_width();
    let wrap = width - 24.0 - 96.0;
    let galley = ui.painter().layout(
        text.to_owned(),
        ui::font_id(&type_ramp::BODY),
        colour(palette::TEXT),
        wrap,
    );
    let height = (galley.size().y + 22.0).max(ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let response = ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, text));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let knob = if still(ui) {
        f32::from(u8::from(on))
    } else {
        ui.ctx()
            .animate_bool_with_time(response.id.with("knob"), on, HOVER_SECONDS)
    };
    let painter = ui.painter();
    paint_glass(painter, rect, lit, if on { palette::AMBER } else { palette::AMBER_DIM });
    painter.galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y * 0.5),
        galley,
        mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0),
    );
    // The switch: a track that fills amber, and a square knob across it.
    let track = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 24.0 - 22.0, rect.center().y),
        egui::vec2(44.0, 20.0),
    );
    painter.rect_filled(track, 0.0, ink(palette::AMBER, 0.85 * knob));
    painter.rect_stroke(
        track,
        0.0,
        egui::Stroke::new(1.0, mix(palette::TEXT_MUTED, palette::AMBER, knob, 1.0)),
        egui::StrokeKind::Inside,
    );
    let x = track.left() + 3.0 + (track.width() - 20.0) * ease_out(knob);
    painter.rect_filled(
        egui::Rect::from_min_size(egui::pos2(x, track.top() + 3.0), egui::vec2(14.0, 14.0)),
        0.0,
        mix(palette::TEXT_MUTED, palette::ON_AMBER, knob, 1.0),
    );
    ui.add_space(4.0);
    response.clicked()
}

/// A number set along a track: dragged or pressed along it, or stepped by
/// `step` with left and right while it has the focus.
pub(super) fn stepper(
    ui: &mut Ui,
    text: &str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
) -> Option<f32> {
    stepper_with(ui, text, value, range, step, &format!("{value:.2}"), None, None, ROW_HEIGHT)
}

/// **A level**: a stepper from off to full by twentieths, its figure a
/// percentage and a DEFAULT key where it has been moved.
pub(super) fn level_row(ui: &mut Ui, text: &str, value: f32, default: f32) -> Option<f32> {
    let figure = crate::sound_settings::level_words(value);
    stepper_with(
        ui,
        text,
        value,
        0.0..=1.0,
        0.05,
        &figure,
        Some(default),
        None,
        ROW_HEIGHT,
    )
}

/// **A stepper with its figure written by the caller**, and, given a
/// default, a mark on the track where the default stands and a DEFAULT key
/// on the row, left of the figure, that returns it there (lit while the
/// value is elsewhere: the MechLab's RESET is the menu's convention, a key
/// that resets what it stands beside). The key is the pointer's: Left and
/// Right step the row, so a pad could not reach it, and Enter or the pad's
/// A on the row does the same, its picture on the key meanwhile. A lever
/// set over the row is named in amber
/// before the key, as a choice row names its. `row` is the row's height.
#[allow(clippy::too_many_arguments)]
fn stepper_with(
    ui: &mut Ui,
    text: &str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    figure: &str,
    default: Option<f32>,
    lever: Option<String>,
    row: f32,
) -> Option<f32> {
    if super::shell_touch::touch_rows(ui.ctx()) {
        // The kit's stepper (no slider in a scroll): the figure in it, a
        // track's words after it under the label, or the lever's name.
        let (shown, rest) = match figure.split_once(" (") {
            Some((shown, rest)) => (shown.to_uppercase(), Some(rest.trim_end_matches(')').to_owned())),
            None => (figure.to_uppercase(), None),
        };
        let (low, high) = (*range.start(), *range.end());
        super::shell_touch::next_row_sub(
            ui.ctx(),
            lever.map(|lever| (lever, false)).or(rest.map(|rest| (rest, false))),
        );
        let stepped = super::shell_touch::step_row(
            ui,
            text,
            &shown,
            value > low + f32::EPSILON,
            value < high - f32::EPSILON,
        )
        .map(|by| ((value + f32::from(by) * step) / step).round() * step)
        .map(|v| v.clamp(low, high))
        .filter(|v| (v - value).abs() > f32::EPSILON);
        let away = default.filter(|default| (value - default).abs() > f32::EPSILON);
        return stepped.or_else(|| {
            away.filter(|_| super::shell_touch::returned_to_default(ui, text))
        });
    }
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, row),
        egui::Sense::click_and_drag(),
    );
    let response = ui::follow_focus(response);
    response.widget_info(|| {
        egui::WidgetInfo::slider(true, f64::from(value), text)
    });
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let (low, high) = (*range.start(), *range.end());
    let track = egui::Rect::from_min_max(
        egui::pos2(rect.right() - 24.0 - 240.0, rect.center().y - 3.0),
        egui::pos2(rect.right() - 24.0, rect.center().y + 3.0),
    );
    let mut next = None;
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if left {
            next = Some(value - step);
        } else if right {
            next = Some(value + step);
        }
    }
    let pointer = response
        .interact_pointer_pos()
        .filter(|at| (response.dragged() || response.clicked()) && at.x >= track.left() - 12.0);
    if let Some(at) = pointer {
        let t = ((at.x - track.left()) / track.width()).clamp(0.0, 1.0);
        next = Some(low + (high - low) * t);
    }
    let next = next
        .map(|v| ((v / step).round() * step).clamp(low, high))
        .filter(|v| (v - value).abs() > f32::EPSILON);

    let painter = ui.painter();
    paint_glass(painter, rect, lit, palette::AMBER_DIM);
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        ui::font_id(&type_ramp::BODY),
        colour(palette::TEXT),
    );
    painter.galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y * 0.5),
        galley,
        mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0),
    );
    let figure = tracked(painter, figure, 18.0, 0.06, true);
    let figure_left = track.left() - 18.0 - figure.size().x;
    painter.galley(
        egui::pos2(figure_left, rect.center().y - figure.size().y * 0.5),
        figure,
        colour(palette::AMBER),
    );
    let share = ((value - low) / (high - low)).clamp(0.0, 1.0);
    painter.rect_filled(track, 0.0, ink(palette::TEXT_MUTED, 0.35));
    painter.rect_filled(
        egui::Rect::from_min_size(track.min, egui::vec2(track.width() * share, track.height())),
        0.0,
        ink(palette::AMBER, 1.0),
    );
    // **The default's mark**: a tick through the track, over and under it,
    // which the knob covers while it stands there.
    if let Some(default) = default {
        let at = track.left() + track.width() * ((default - low) / (high - low)).clamp(0.0, 1.0);
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(at, track.center().y), egui::vec2(2.0, 26.0)),
            0.0,
            colour(palette::TEXT_TITLE),
        );
    }
    let x = track.left() + track.width() * share;
    painter.rect_filled(
        egui::Rect::from_center_size(egui::pos2(x, track.center().y), egui::vec2(8.0, 18.0)),
        0.0,
        mix(palette::AMBER, palette::AMBER_BRIGHT, lit, 1.0),
    );
    let mut next = next;
    let row_response = response;
    let mut left = figure_left - 14.0;
    if let Some(default) = default {
        let away = (value - default).abs() > f32::EPSILON;
        let galley = tracked(ui.painter(), "DEFAULT", 14.0, 0.1, true);
        let w = (galley.size().x + 36.0).max(116.0);
        let height = row - 16.0;
        let cell = egui::Rect::from_min_size(
            egui::pos2(left - w, rect.center().y - height * 0.5),
            egui::vec2(w, height),
        );
        left -= w + 4.0;
        let response = ui.interact(
            cell,
            ui.id().with((text, "default")),
            // Clicked, and never focused.
            if away { egui::Sense::CLICK } else { egui::Sense::hover() },
        );
        let response = if away {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, away, "DEFAULT")
        });
        let ringed = away && row_response.has_focus();
        let key_lit = if away { self::lit(ui, &response) } else { 0.0 };
        let painter = ui.painter();
        paint_glass(painter, cell, key_lit, palette::AMBER_DIM);
        painter.galley(
            cell.center() - galley.size() * 0.5,
            galley,
            if away {
                mix(palette::TEXT, palette::TEXT_TITLE, key_lit, 1.0)
            } else {
                ink(palette::TEXT_MUTED, 0.6)
            },
        );
        if ringed {
            crate::pad_badges::badge(ui.painter(), cell, crate::pad::PadButton::South);
        }
        if away && response.clicked()
            || ringed && ui.input(|i| i.key_pressed(egui::Key::Enter))
        {
            next = Some(default);
        }
    }
    if let Some(lever) = lever {
        badge(ui, &lever, left + 6.0, rect.center().y);
    }
    ui.add_space(4.0);
    next
}

/// **The Field of view row's hint** at the narrow end (ADR 0153): what the
/// Graphics page says under the row when `graphics_settings::dash_hint`
/// holds.
const SOFTWARE_WARNING: &str = "Software uses original graphics and flat terrain. Choose Classic or Enhanced separately.";

const DASH_HINT: &str = "Displays out of view? Press End in flight for the Quiet HUD.";

/// A saved career in the list: its name over its details, the selected one
/// held lit; answers whether it was pressed.
pub(super) fn slot_row(ui: &mut Ui, selected: bool, title: &str, detail: &str) -> bool {
    slot_row_with(ui, None, selected, title, detail).clicked()
}

/// [`slot_row`], answering the row's response; with `id`, the row is that
/// control, so a list can find it before it is drawn.
fn slot_row_with(
    ui: &mut Ui,
    id: Option<egui::Id>,
    selected: bool,
    title: &str,
    detail: &str,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = match id {
        Some(id) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::hover());
            (rect, ui.interact(rect, id, egui::Sense::click()))
        }
        None => ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::click()),
    };
    let response = ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, title)
    });
    claim_focus(ui, &response);
    let lit = lit(ui, &response).max(if selected { 0.7 } else { 0.0 });
    let painter = ui.painter();
    paint_glass(painter, rect, lit, if selected { palette::AMBER } else { palette::AMBER_DIM });
    if selected {
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, ink(palette::AMBER, 0.55)),
            egui::StrokeKind::Inside,
        );
    }
    let name = tracked(painter, &title.to_uppercase(), 18.0, 0.08, true);
    let x = rect.left() + 24.0 + 6.0 * lit;
    let name_height = name.size().y;
    painter.galley(
        egui::pos2(x, rect.top() + 9.0),
        name,
        if selected {
            colour(palette::AMBER_BRIGHT)
        } else {
            mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
        },
    );
    let line = painter.layout(
        detail.to_owned(),
        ui::font_id(&type_ramp::LIST_SUB),
        colour(palette::TEXT_MUTED),
        rect.width() - 48.0,
    );
    painter.galley(
        egui::pos2(x, rect.top() + 11.0 + name_height),
        line,
        colour(palette::TEXT_MUTED),
    );
    response
}

/// A section's name, in the strap's letter-spaced capitals.
pub(super) fn section(ui: &mut Ui, text: &str) {
    if super::shell_touch::touch_rows(ui.ctx()) {
        super::shell_touch::heading_row(ui, text);
        return;
    }
    let galley = tracked(ui.painter(), &text.to_uppercase(), 12.0, 0.18, false);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), galley.size().y + 8.0),
        egui::Sense::hover(),
    );
    ui.painter()
        .galley(rect.min, galley, colour(palette::AMBER_DIM));
}

/// A line of explanation under a control.
pub(super) fn note(ui: &mut Ui, text: &str) {
    if super::shell_touch::touch_rows(ui.ctx()) {
        super::shell_touch::note_row(ui, text);
        return;
    }
    ui.label(
        RichText::new(text)
            .font(ui::font_id(&type_ramp::LIST_SUB))
            .color(colour(palette::TEXT_MUTED)),
    );
}

/// The notice, in the footer beside the page's buttons.
fn notice_text(ui: &mut Ui, notice: &Option<String>) {
    if let Some(text) = notice {
        ui.add_space(16.0);
        ui.label(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BODY))
                .color(colour(palette::AMBER_BRIGHT)),
        );
    }
}

/// **REPORT A PROBLEM** (ADR 0195), in the Options page's footer under
/// every tab, where a player looking for anything that is not play looks:
/// the problem report made beside the logs and its folder opened, and a
/// line saying which file to attach.
pub(super) fn report_problem(ui: &mut Ui) {
    if action(ui, "REPORT A PROBLEM", Kind::Secondary) {
        crate::reporting::report_from_menu();
    }
    if let Some(text) = crate::reporting::menu_notice() {
        ui.add_space(16.0);
        ui.label(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BODY))
                .color(colour(palette::TEXT_MUTED)),
        );
    }
    report_form(ui.ctx());
}

/// **The report form** (ADR 0195's amendments), open once REPORT A PROBLEM
/// has made the zip, unless the relay is off: that the words will be public,
/// a title and the player's text, the consent line that says exactly what
/// SEND posts and where, a preview of the issue, and SEND or CANCEL. Nothing
/// is sent before SEND (`mercs_master::report::form`). The middle scrolls
/// where the screen is short; that the words will be public, how the send
/// stands and the buttons are always in view.
pub(super) fn report_form(context: &egui::Context) {
    use crate::reporting::relay::{self, Stage};
    if !relay::is_open() {
        return;
    }
    let screen = context.screen_rect().size();
    let (width, margin) = if ui::touch::kit::fitted(context) {
        (screen.x * 0.9 - 56.0, 12)
    } else {
        ((screen.x * 0.6).clamp(520.0, 980.0), 22)
    };
    // What is left of the screen for the middle, the rest at its tallest.
    let middle = (screen.y - 256.0).max(120.0);
    egui::Window::new("report-form")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(width, 0.0))
        .frame(
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(238))
                .stroke(egui::Stroke::new(1.0, ink(palette::AMBER_DIM, 0.7)))
                .inner_margin(egui::Margin::symmetric(28, margin)),
        )
        .show(context, |ui| {
            let mut done = false;
            relay::with(|form| {
                ui.label(
                    RichText::new("REPORT A PROBLEM")
                        .font(ui::font_id(&type_ramp::LIST_TITLE))
                        .color(colour(palette::AMBER_BRIGHT)),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(form.public_notice())
                        .font(ui::font_id(&type_ramp::BODY))
                        .color(colour(palette::AMBER_BRIGHT)),
                );
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .id_salt("report-form-middle")
                    // The window asks for no height, so the area asks for its own.
                    .min_scrolled_height(middle)
                    .max_height(middle)
                    .show(ui, |ui| report_form_middle(ui, form));
                ui.add_space(12.0);
                let stage = form.stage();
                let status = match &stage {
                    Stage::Editing => form.ready().err().map(|why| (why, palette::TEXT_MUTED)),
                    Stage::Sending => {
                        ui.ctx().request_repaint();
                        Some(("Sending\u{2026}".to_owned(), palette::AMBER_BRIGHT))
                    }
                    Stage::Sent { issue, url } => Some((
                        format!("Sent as issue {issue}. Thank you. You can follow it at {url}"),
                        palette::AMBER_BRIGHT,
                    )),
                    Stage::Kept(what) => Some((what.clone(), palette::AMBER_BRIGHT)),
                    Stage::Failed(why) => Some((why.clone(), palette::DANGER)),
                };
                if let Some((line, ink)) = status {
                    ui.label(
                        RichText::new(line)
                            .font(ui::font_id(&type_ramp::BODY))
                            .color(colour(ink)),
                    );
                    ui.add_space(8.0);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(
                        ui,
                        if form.done() { "DONE" } else { "CANCEL" },
                        Kind::Secondary,
                    ) {
                        done = true;
                    }
                    // The zip can still be handed over another way.
                    if matches!(stage, Stage::Failed(_))
                        && action(ui, "OPEN THE FOLDER", Kind::Secondary)
                    {
                        crate::reporting::open_folder(&form.zip);
                    }
                    if form.ready().is_ok() && action(ui, "SEND", Kind::Primary) {
                        form.send();
                    }
                });
            });
            if done {
                relay::close();
            }
        });
}

/// The form's own words and what they become, between its head and its foot.
fn report_form_middle(ui: &mut Ui, form: &mut crate::reporting::relay::Form) {
    let wide = ui.available_width();
    let title = ui.add(
        egui::TextEdit::singleline(&mut form.title)
            .font(ui::font_id(&type_ramp::BODY))
            .desired_width(wide)
            .hint_text("A short title"),
    );
    crate::osk::offer(ui.ctx(), &title, "Title", &form.title, false);
    ui.add_space(8.0);
    let text = ui.add(
        egui::TextEdit::multiline(&mut form.text)
            .font(ui::font_id(&type_ramp::BODY))
            .desired_width(wide)
            .desired_rows(4)
            .hint_text("What happened? (you may leave this empty)"),
    );
    crate::osk::offer(ui.ctx(), &text, "What happened", &form.text, false);
    ui.add_space(12.0);
    ui.label(
        RichText::new("What everyone will read")
            .font(ui::font_id(&type_ramp::LIST_SUB))
            .color(colour(palette::TEXT_MUTED)),
    );
    egui::Frame::new()
        .fill(egui::Color32::from_black_alpha(120))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(form.preview())
                    .font(egui::FontId::monospace(15.0))
                    .color(colour(palette::TEXT_MUTED)),
            );
        });
    ui.add_space(10.0);
    ui.label(
        RichText::new(form.consent())
            .font(ui::font_id(&type_ramp::LIST_SUB))
            .color(colour(palette::TEXT)),
    );
}

/// A control's glass: the column button's, at rest darker and with its
/// sweep reaching further as `lit` rises.
pub(super) fn paint_glass(painter: &egui::Painter, rect: egui::Rect, lit: f32, accent: theme::Colour) {
    let lit = ease_out(lit);
    painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(96));
    gradient(
        painter,
        egui::Rect::from_min_size(
            rect.min,
            egui::vec2((0.2 + 0.8 * lit) * rect.width(), rect.height()),
        ),
        ink(palette::AMBER, 0.24 * lit),
        egui::Color32::TRANSPARENT,
    );
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, ink(palette::STROKE_CONTROL, 1.0)),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(2.0 + 4.0 * lit, rect.height())),
        0.0,
        mix(accent, palette::AMBER_BRIGHT, lit, 1.0),
    );
}

fn chevron_at(painter: &egui::Painter, x: f32, cy: f32, fill: egui::Color32) {
    let half = 6.0;
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(x - half * 0.8, cy - half),
            egui::pos2(x + half * 0.6, cy),
            egui::pos2(x - half * 0.8, cy + half),
        ],
        fill,
        egui::Stroke::NONE,
    ));
}

/// How lit a control is: 1 under the pointer or holding the focus.
pub(super) fn lit(ui: &Ui, response: &egui::Response) -> f32 {
    let hot = response.hovered() || response.has_focus();
    if still(ui) {
        f32::from(u8::from(hot))
    } else {
        ui.ctx()
            .animate_bool_with_time(response.id.with("lit"), hot, HOVER_SECONDS)
    }
}

/// Whether the title is held still for the self-test (`title_screen::STILL`).
fn still(ui: &Ui) -> bool {
    ui.ctx()
        .data(|d| d.get_temp::<bool>(egui::Id::new(STILL)))
        .unwrap_or(false)
}

/// Take the focus if this page has just arrived and nothing on it has yet.
pub(super) fn claim_focus(ui: &Ui, response: &egui::Response) {
    let id = egui::Id::new(FOCUS_FIRST);
    if ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        ui.ctx().data_mut(|d| d.remove::<bool>(id));
        response.request_focus();
    }
}

#[cfg(test)]
mod report_tests {
    use super::*;

    /// **REPORT A PROBLEM, clicked with the relay off**, makes the problem
    /// report in the logs' folder and the footer then names the file to
    /// attach (ADR 0195). The
    /// folder and the three settings files are a scratch folder's, so
    /// nothing of this machine's is read or written, and a test's click
    /// opens no folder.
    #[test]
    fn report_a_problem_makes_the_report_and_names_the_file() {
        let dir = std::env::temp_dir().join(format!("mercs-report-button-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut held = crate::test_switches::Environment::hold();
        held.set(crate::reporting::LOGS_LEVER, dir.join("logs"));
        held.set(mercs_master::report::form::RELAY_LEVER, "off");
        for (lever, file) in [("MERCS_GRAPHICS", "graphics.json"), ("MERCS_CONTROLS", "controls.json"), ("MERCS_INSTALL", "install.json")] {
            held.set(lever, dir.join(file));
        }
        std::fs::write(dir.join("graphics.json"), "{\"version\":9}").unwrap();
        crate::reporting::clear_menu_notice();
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let mut button = None;
        let frame = |events: Vec<egui::Event>, button: &mut Option<egui::Pos2>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0))),
                events,
                ..egui::RawInput::default()
            };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    ui.horizontal(|ui| {
                        let at = ui.cursor().min;
                        report_problem(ui);
                        *button = Some(at + egui::vec2(12.0, BUTTON_HEIGHT * 0.5));
                    });
                });
            });
        };
        frame(Vec::new(), &mut button);
        let at = button.expect("the footer drew its button");
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
        for events in [vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)], Vec::new()] {
            frame(events, &mut button);
        }
        let notice = crate::reporting::menu_notice().expect("the click left a line");
        let zips: Vec<String> = std::fs::read_dir(dir.join("logs")).unwrap()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with("report-") && name.ends_with(".zip"))
            .collect();
        assert_eq!(zips.len(), 1, "{zips:?}");
        assert!(notice.starts_with(&zips[0]), "{notice}");
        assert!(notice.contains("attach it to your message"), "{notice}");
        crate::reporting::clear_menu_notice();
        drop(held);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **The form stays on its screen with its buttons**, on a small window,
    /// a full one and the phone's touch frame, with long words and a refusal
    /// showing. `MERCS_REVIEW_UI` names a folder to draw each into.
    #[test]
    fn the_report_form_fits_its_screens() {
        use crate::reporting::relay;
        let zip =
            std::env::temp_dir().join(format!("mercs-report-fits-{}.zip", std::process::id()));
        std::fs::write(&zip, vec![0x50; 300_000]).unwrap();
        for (w, h, phone) in [(1280, 720, false), (1920, 1080, false), (2992, 1344, true)] {
            // Nothing listens at the discard port: the send is refused.
            relay::open(&zip, "http://127.0.0.1:9".into());
            relay::with(|form| {
                form.title = "The game froze when the dropship landed".into();
                form.text = "Second mission of the career, Enhanced rules.\n".repeat(8);
                form.send();
            });
            while relay::with(|f| f.stage()) == Some(relay::Stage::Sending) {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let mut host = crate::ui::UiHost::new();
            if phone {
                host.set_touch(true);
                host.set_display_density(3.0);
                host.fit_touch_frame();
            }
            let mut frame = mercs_render::raster::Framebuffer::new(w, h);
            for _ in 0..4 {
                let (paint, _) = host.run((w, h), report_form);
                frame.clear_transparent();
                paint.paint(&mut frame);
            }
            if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                image::RgbaImage::from_raw(w, h, frame.colour.into_flattened())
                    .unwrap()
                    .save(std::path::PathBuf::from(dir).join(format!("game-report-{w}.png")))
                    .unwrap();
            }
            let screen = host.context().screen_rect();
            let form = host
                .context()
                .memory(|m| m.area_rect(egui::Id::new("report-form")))
                .expect("the form is open");
            assert!(
                screen.contains_rect(form),
                "{w} x {h}: {form:?} on {screen:?}"
            );
            // Long words are given the room there is.
            assert!(
                form.height() > 0.8 * screen.height().min(720.0),
                "{w} x {h}: {form:?} on {screen:?}"
            );
            relay::close();
        }
        let _ = std::fs::remove_file(&zip);
    }

    /// **The form over a real report, sent with the keyboard**: the zip the
    /// game makes, the player's words cleaned, SEND, and what the relay got.
    /// The relay is a stand-in on the loopback, or the one `MERCS_TEST_RELAY`
    /// names (`tools/master-server/dev/smoke-local.mjs`).
    #[test]
    fn a_report_is_sent_from_the_options_page() {
        use crate::reporting::relay::{self, Stage};
        use mercs_master::stand_in::{Answer, StandIn};
        let stand_in = StandIn::start(|_| Answer::json(201, r#"{"id":"0123456789abcdef0123456789abcdef","issue":7,"url":"https://github.com/Alopexus/OpenMercs/issues/7"}"#.into())).unwrap();
        let named = std::env::var("MERCS_TEST_RELAY").ok();
        let dir = std::env::temp_dir().join(format!("mercs-report-send-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut held = crate::test_switches::Environment::hold();
        held.set(crate::reporting::LOGS_LEVER, dir.join("logs"));
        held.set(
            mercs_master::report::form::RELAY_LEVER,
            named.clone().unwrap_or_else(|| stand_in.url()),
        );
        for (lever, file) in [
            ("MERCS_GRAPHICS", "graphics.json"),
            ("MERCS_CONTROLS", "controls.json"),
            ("MERCS_INSTALL", "install.json"),
        ] {
            held.set(lever, dir.join(file));
        }
        crate::reporting::report_from_menu();
        assert!(relay::is_open(), "{:?}", crate::reporting::menu_notice());
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "ann".into());
        relay::with(|form| {
            form.title = "Froze when the dropship landed".into();
            form.text = format!("See C:\\Users\\{user}\\shot.png, mail {user}@example.com.");
        });
        let mut host = crate::ui::UiHost::new();
        let mut frame = |key: Option<egui::Key>, focus: Option<egui::Id>| {
            if let Some(id) = focus {
                host.context().memory_mut(|m| m.request_focus(id));
            }
            if let Some(key) = key {
                host.push_key(key);
            }
            for _ in 0..2 {
                let _ = host.run((1920, 1080), report_form);
            }
            let id = host.context().memory(|m| m.focused())?;
            Some((id, host.context().read_response(id)?.rect))
        };
        frame(None, None);
        let mut stops: Vec<(egui::Id, egui::Rect)> = Vec::new();
        for _ in 0..12 {
            if let Some(stop) = frame(Some(egui::Key::Tab), None)
                && !stops.iter().any(|(id, _)| *id == stop.0)
            {
                stops.push(stop);
            }
        }
        // SEND is the leftmost of the buttons.
        let send = stops
            .iter()
            .filter(|(_, r)| (r.height() - BUTTON_HEIGHT).abs() < 1.0)
            .min_by(|a, b| a.1.left().total_cmp(&b.1.left()))
            .expect("the buttons");
        let at = frame(None, Some(send.0));
        assert_eq!(at.map(|(id, _)| id), Some(send.0), "{stops:?}");
        frame(Some(egui::Key::Enter), None);
        let start = std::time::Instant::now();
        let stage = || relay::with(|form| form.stage()).expect("SEND keeps the form open");
        while stage() == Stage::Sending {
            assert!(start.elapsed().as_secs() < 60);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            matches!(stage(), Stage::Sent { .. }),
            "{:?}, SEND at {send:?} of {stops:?}",
            stage()
        );
        if named.is_none() {
            let seen = stand_in.requests();
            assert_eq!(seen.len(), 1);
            let body = String::from_utf8_lossy(&seen[0].body);
            assert!(
                body.contains("See C:\\Users\\<user>\\shot.png, mail <email>."),
                "{body}"
            );
            assert!(body.contains("system.txt"), "the zip the game made");
        }
        relay::close();
        drop(held);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod options_tabs_tests {
    include!("options_tabs_tests.rs");
}
