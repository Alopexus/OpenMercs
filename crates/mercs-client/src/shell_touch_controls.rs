// ---------------------------------------------------------------- Controls

// **Board 4's Controls** (`docs/design/touch-shell/touch-board-4.md`,
// decision 8: "Controls stay input-device pages, at touch sizes"): the
// Options page's CONTROLS tab on the touch frame. CONTROLLER / FLIGHT
// DEVICES, then SETTINGS / BUTTONS, as segments at y 72; the pad drawn in
// the left column (320 x 160 at y 128) with its two segments under it at
// y 296; the rows 584 wide at x 352 from y 128, in a scroll a finger drags.
// The desktop's radios are segments or cells, its sliders steppers whose
// value a tap types (the keyboard on its figures), its checkboxes switch
// rows, its buttons the kit's.
//
// **No second copy of the page's logic**: the state and every rule are
// `crate::controls_page`'s, and each press here is the desktop page's own
// call (`campaign.rs`'s `controls_page`, `devices_page.rs`): `Page::save`,
// `capture`, `reset_to_defaults`, `devices_page::show_view`, the head
// tracking field's `ticked` and `apply`, `apply_profile`, `bind_by_moving`,
// `answer`, `devices_page::keep_settings` and the rest.

/// The CONTROLLER half's sub-page (a context key): 0 SETTINGS, 1 BUTTONS.
pub(super) const CONTROLS_SUB: &str = "touch-controls-sub";
/// A stepper's value being typed (a context key by the row's label): its
/// text so far.
const CONTROLS_TYPING: &str = "touch-controls-typing";
/// A typed figure refused (a context key): its reason, for the bar.
const CONTROLS_REFUSED: &str = "touch-controls-refused";

/// Board 4's Controls measures: the left column (the pad drawn, 320 x 160
/// at y 128; its segments at y 296), the rows at x 352, 584 wide, from
/// y 128 to the rows' foot (352).
const CONTROLS_TOP: f32 = 128.0;
const CONTROLS_LEFT_WIDTH: f32 = 320.0;
const CONTROLS_PAD_HEIGHT: f32 = 160.0;
const CONTROLS_SEGMENTS_TOP: f32 = 296.0;
const CONTROLS_RIGHT: f32 = 352.0;
const CONTROLS_RIGHT_WIDTH: f32 = 584.0;
/// A button in a row or the rows' flow: 48 high, as wide as its words
/// ask, 80 at least.
const CONTROLS_BUTTON: f32 = 96.0;

/// The words of the bar's hint on SETTINGS (the board's line).
const CONTROLS_HINT: &str =
    "The sliders are steppers; a tap on the value opens the number keys to type it.";

/// The CONTROLLER half's sub-page: SETTINGS (false) or BUTTONS (true).
fn controls_buttons(context: &egui::Context) -> bool {
    context
        .data(|d| d.get_temp::<usize>(egui::Id::new(CONTROLS_SUB)))
        .unwrap_or(0)
        == 1
}

/// **A newly focused part scrolls itself in** (`show_in_scroll`), with
/// what follows it, as `option_row` does: the pad's step sets the focus
/// between passes, and a stop wholly past the pane's edge is none. The
/// look ahead is 140, past a paragraph between two stops (the devices'
/// column has one of 80 between APPLY and the name).
fn controls_scroll_in(context: &egui::Context, id: egui::Id, rect: egui::Rect) {
    let seen = context
        .data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::new(OPTION_FOCUS_SEEN)))
        .flatten();
    if context.memory(|m| m.has_focus(id)) && seen != Some(id) {
        show_in_scroll(
            context,
            egui::Rangef::new(rect.top() - 64.0, rect.bottom() + 140.0),
        );
    }
}

/// **A kit button in the rows' flow**, `width` wide (the row's whole width
/// when `None`), 48 high with 4 above and below.
fn controls_flow_button(ui: &mut Ui, id: egui::Id, label: &str, width: Option<f32>) -> bool {
    let whole = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(whole, 56.0), egui::Sense::hover());
    let w = width.unwrap_or(whole - 24.0);
    let place = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.top() + 4.0),
        egui::vec2(w, kit::GLASS_HEIGHT),
    );
    let pressed = kit::button(ui, id, place, label, Kind::Glass, true).clicked();
    controls_scroll_in(ui.ctx(), id, place);
    pressed
}

/// **Buttons side by side in the rows' flow**, each `width` wide, 8 apart,
/// from the row's left: answers the index pressed.
fn controls_flow_buttons(ui: &mut Ui, id: &str, labels: &[&str], width: f32) -> Option<usize> {
    controls_flow_buttons_at(ui, id, labels, width, false)
}

/// [`controls_flow_buttons`], against the row's right when `right` (the
/// bindings' rows: the pad's Down from them goes on to the column's
/// buttons, which sit at its right, and not across to the devices').
fn controls_flow_buttons_at(
    ui: &mut Ui,
    id: &str,
    labels: &[&str],
    width: f32,
    right: bool,
) -> Option<usize> {
    let whole = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(whole, 56.0), egui::Sense::hover());
    let span = labels.len() as f32 * (width + kit::GAP) - kit::GAP;
    let start = if right {
        rect.right() - 12.0 - span
    } else {
        rect.left() + 12.0
    };
    let mut pressed = None;
    for (index, label) in labels.iter().enumerate() {
        let place = egui::Rect::from_min_size(
            egui::pos2(start + index as f32 * (width + kit::GAP), rect.top() + 4.0),
            egui::vec2(width, kit::GLASS_HEIGHT),
        );
        let button = egui::Id::new((id, *label));
        if kit::button(ui, button, place, label, Kind::Glass, true).clicked() {
            pressed = Some(index);
        }
        controls_scroll_in(ui.ctx(), button, place);
    }
    pressed
}

/// **A paragraph of the rows** (14/20 Barlow, or 12 mono for a device's
/// identity), 12 in from the sides, in `ink`.
fn controls_note(ui: &mut Ui, text: &str, size: f32, face: Face, ink: theme::Colour) {
    if text.is_empty() {
        return;
    }
    let width = ui.available_width();
    let painter = ui.painter().clone();
    let galley = kit::text(&painter, text, size, face, 0.0, Some(width - 24.0));
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, galley.size().y + 12.0),
        egui::Sense::hover(),
    );
    painter.galley(rect.min + egui::vec2(12.0, 6.0), galley, kit::colour(ink));
}

/// **A text field** of the page (the head tracking address, a profile's
/// name) at `rect`: the kit's field (48, 16 Barlow, its label in the
/// box), offered to the touch keyboard under `label`. Answers the edit's
/// response.
fn controls_field(
    ui: &mut Ui,
    rect: egui::Rect,
    id: egui::Id,
    label: &str,
    text: &mut String,
    hint: &str,
) -> egui::Response {
    let painter = ui.painter().clone();
    let under = ui.painter().add(egui::Shape::Noop);
    let response = ui.put(
        rect,
        egui::TextEdit::singleline(text)
            .id(id)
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
    crate::osk::offer(ui.ctx(), &response, label, text, false);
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
    controls_scroll_in(ui.ctx(), id, rect);
    response
}

/// **A slider of the desktop's as a stepper** (board 4, decision 8): the
/// row (`step_row`, one pad stop, Left and Right step it) with `value` in
/// `decimals`, a step of `step` within `range`; **a tap on the value opens
/// the touch keyboard on its figures** (`osk::open_numbers`) to type it,
/// clamped to the range as the desktop's typed figure is, and a figure
/// that does not read refused in the bar. Answers whether it changed.
fn controls_step(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    decimals: usize,
) -> bool {
    let context = ui.ctx().clone();
    let key = egui::Id::new((CONTROLS_TYPING, label));
    let mut typing = context.data(|d| d.get_temp::<String>(key));
    let (low, high) = (*range.start(), *range.end());
    let words = format!("{:.*}", decimals, *value);
    let (left, top, width) = (ui.cursor().left(), ui.cursor().top(), ui.available_width());
    let enabled = ui.is_enabled();
    let by = step_row(
        ui,
        label,
        if typing.is_some() { "" } else { &words },
        *value > low,
        *value < high,
    );
    let rect = egui::Rect::from_min_max(
        egui::pos2(left, top),
        egui::pos2(left + width, ui.cursor().top()),
    );
    let mut changed = false;
    if let Some(by) = by {
        let next = ((*value + f32::from(by) * step) / step).round() * step;
        *value = next.clamp(low, high);
        changed = true;
    }
    let shown = kit::stepper_rects(rect.right() - 12.0, rect.center().y)[1];
    // The value's box, as the board draws it: a tap types it.
    ui.painter().rect_stroke(
        shown,
        0.0,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(31)),
        egui::StrokeKind::Inside,
    );
    let field = key.with("field");
    if typing.is_none() && enabled {
        // The value takes a finger, never the focus: the row is the stop.
        let tap = ui.interact(shown, key.with("value"), egui::Sense::CLICK);
        tap.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Type the value")
        });
        if tap.clicked() {
            typing = Some(words.clone());
            crate::osk::open_numbers(&context, field);
        }
    }
    if let Some(mut text) = typing {
        ui.painter()
            .rect_filled(shown, 0.0, kit::colour(palette::FIELD_BLACK));
        let response = ui.put(
            shown,
            egui::TextEdit::singleline(&mut text)
                .id(field)
                .frame(false)
                .min_size(shown.size())
                .font(egui::FontId::new(
                    kit::sizes().size(kit::STEPPER_VALUE_SIZE, Face::Mono),
                    egui::FontFamily::Name("mono-400".into()),
                ))
                .text_color(kit::colour(palette::AMBER))
                .horizontal_align(Align::Center)
                .vertical_align(Align::Center),
        );
        ui.painter().rect_stroke(
            shown,
            0.0,
            egui::Stroke::new(1.0, kit::colour(palette::AMBER)),
            egui::StrokeKind::Inside,
        );
        crate::osk::offer(&context, &response, label, &text, false);
        let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if response.lost_focus() || (!response.has_focus() && !crate::osk::is_open(&context)) {
            context.data_mut(|d| d.remove::<String>(key));
            if !escaped {
                match text.trim().parse::<f32>() {
                    Ok(typed) if typed.is_finite() => {
                        *value = typed.clamp(low, high);
                        changed = true;
                        context.data_mut(|d| d.remove::<String>(egui::Id::new(CONTROLS_REFUSED)));
                    }
                    _ => context.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new(CONTROLS_REFUSED),
                            format!(
                                "\"{}\" is not a figure: {label} stays {words}.",
                                text.trim()
                            ),
                        );
                    }),
                }
            }
        } else {
            context.data_mut(|d| d.insert_temp(key, text));
        }
    }
    changed
}

/// **The Controls tab's body** (board 4, decision 8): the segments at y 72
/// and the sub-page shown, the CONTROLLER half's SETTINGS or BUTTONS or
/// the FLIGHT DEVICES.
fn controls_tab(ui: &mut Ui, frame: &Frame) {
    use crate::controls_page::View;
    let context = ui.ctx().clone();
    let buttons = controls_buttons(&context);
    // The rows' second lines and widths are the Options rows' own.
    context.data_mut(|d| {
        d.insert_temp(egui::Id::new(OPTION_FULL), false);
        d.remove_temp::<(String, bool)>(egui::Id::new(OPTION_SUB));
    });
    crate::controls_page::with(|page| {
        // Another sub-page: no row of it is marked yet.
        let shown = format!("{:?}-{buttons}", page.flight.view);
        let key = egui::Id::new("touch-controls-shown");
        if context.data(|d| d.get_temp::<String>(key)).as_ref() != Some(&shown) {
            context.data_mut(|d| {
                d.insert_temp(key, shown);
                d.remove::<(egui::Id, egui::Rect)>(egui::Id::new(OPTION_EXPLAINED));
            });
        }
        let painter = ui.painter().clone();
        let mut x = kit::MARGIN;
        for (view, name, w) in [
            (View::Controller, "CONTROLLER", 152.0),
            (View::FlightDevices, "FLIGHT DEVICES", 168.0),
        ] {
            let rect = frame.rect(x, OPTION_SUBTAB_TOP, w, kit::GLASS_HEIGHT);
            x += w + kit::GAP;
            if segment(
                ui,
                ("touch-controls-view", name),
                rect,
                name,
                page.flight.view == view,
            ) && page.flight.view != view
            {
                super::devices_page::show_view(page, view);
            }
        }
        if page.flight.view == View::FlightDevices {
            controls_devices(ui, frame, page);
            return;
        }
        x += kit::GAP;
        for (index, name, w) in [(0usize, "SETTINGS", 120.0), (1, "BUTTONS", 112.0)] {
            let rect = frame.rect(x, OPTION_SUBTAB_TOP, w, kit::GLASS_HEIGHT);
            x += w + kit::GAP;
            if segment(
                ui,
                ("touch-controls-sub", name),
                rect,
                name,
                usize::from(buttons) == index,
            ) && usize::from(buttons) != index
            {
                context.data_mut(|d| d.insert_temp(egui::Id::new(CONTROLS_SUB), index));
            }
        }
        let connected = if page.pad.connected {
            format!("Connected: {}", page.pad.name)
        } else {
            "No controller connected".to_owned()
        };
        let room = 960.0 - kit::MARGIN - (x + 8.0);
        let clip = painter.with_clip_rect(frame.rect(x + 8.0, OPTION_SUBTAB_TOP, room, 48.0));
        line_mid(
            &clip,
            frame.at(x + 8.0, 0.0).x,
            frame.at(0.0, OPTION_SUBTAB_TOP + 24.0).y,
            &connected,
            kit::size::LABEL,
            Face::Mono,
            0.0,
            palette::TEXT_MUTED,
            false,
        );
        // The pad drawn, as the desktop draws it, in its box.
        let pad = frame.rect(
            kit::MARGIN,
            CONTROLS_TOP,
            CONTROLS_LEFT_WIDTH,
            CONTROLS_PAD_HEIGHT,
        );
        panel_box(&painter, pad, palette::PANEL_READ, None);
        controls_pad(&painter, pad.shrink(4.0), page);
        let rows = frame.rect(
            CONTROLS_RIGHT,
            CONTROLS_TOP,
            CONTROLS_RIGHT_WIDTH,
            OPTION_ROWS_BOTTOM - CONTROLS_TOP + frame.extra(),
        );
        if buttons {
            controls_layer(ui, frame, page);
            scroll_region(ui, rows, "touch-controls-buttons", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                controls_actions(ui, page);
            });
        } else {
            controls_kind(ui, frame, page);
            scroll_region(ui, rows, "touch-controls-settings", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                controls_settings(ui, page);
            });
        }
    });
}

/// **The pad drawn in its 320 x 160 box** (board 4: "as today, its labels
/// at 12 or more"): the desktop's drawing (`pad_art`, the layer and the
/// drawing the page shows) with each callout's leader and its heading in
/// 12 condensed. At this size the desktop's lines under each heading (the
/// actions) overlap one another and run out of the box, so they are left
/// to BUTTONS, which names every action's button.
fn controls_pad(painter: &egui::Painter, rect: egui::Rect, page: &crate::controls_page::Page) {
    use crate::pad_art::{self, DIAGRAM_MIN, DIAGRAM_SIZE, Side};
    let kind = page.kind();
    let scale = (rect.width() / DIAGRAM_SIZE[0]).min(rect.height() / DIAGRAM_SIZE[1]);
    let origin =
        rect.center() - egui::vec2(DIAGRAM_SIZE[0] * scale * 0.5, DIAGRAM_SIZE[1] * scale * 0.5);
    let at = |point: [f32; 2]| {
        egui::pos2(
            origin.x + (point[0] - DIAGRAM_MIN[0]) * scale,
            origin.y + (point[1] - DIAGRAM_MIN[1]) * scale,
        )
    };
    let painter = painter.with_clip_rect(rect);
    for stroke in &pad_art::art(kind).strokes {
        let points: Vec<egui::Pos2> = stroke.points.iter().map(|point| at(*point)).collect();
        let pen = egui::Stroke::new((stroke.width * scale).max(1.0), kit::colour(palette::TEXT));
        painter.add(if stroke.closed {
            egui::Shape::closed_line(points, pen)
        } else {
            egui::Shape::line(points, pen)
        });
    }
    let leader = egui::Stroke::new(1.0, kit::colour(palette::AMBER_DIM));
    for callout in pad_art::callouts(kind) {
        let (heading, _) = page.callout_text(callout.spot);
        let words = kit::text(
            &painter,
            &heading,
            kit::size::LABEL,
            Face::Condensed,
            0.02,
            None,
        );
        let (point, reach) = match callout.side {
            Side::Left(y) => ([pad_art::LEFT_COLUMN, y], 4.0),
            Side::Right(y) => ([pad_art::RIGHT_COLUMN, y], -4.0),
            Side::Below(x, y) => ([x, y], 0.0),
        };
        let anchor = at(callout.anchor);
        let label = at(point);
        let size = words.size();
        let top_left = match callout.side {
            Side::Left(_) => egui::pos2(label.x - size.x, label.y),
            Side::Right(_) => label,
            Side::Below(..) => egui::pos2(label.x - size.x * 0.5, label.y),
        };
        let end = match callout.side {
            Side::Below(..) => label,
            _ => egui::pos2(label.x + reach, label.y + size.y * 0.5),
        };
        // Kept inside the box at a larger size (`MERCS_TOUCH_SIZES`).
        let top_left = egui::pos2(
            top_left
                .x
                .clamp(rect.left(), (rect.right() - size.x).max(rect.left())),
            top_left.y.min(rect.bottom() - size.y),
        );
        let end = match callout.side {
            Side::Below(..) => egui::pos2(label.x, top_left.y),
            _ => end,
        };
        painter.line_segment([anchor, end], leader);
        painter.circle_stroke(anchor, 2.0, leader);
        painter.galley(top_left, words, kit::colour(palette::AMBER));
    }
}

/// SETTINGS' segments under the pad: XBOX / PLAYSTATION (the desktop's
/// radios), the drawing and the buttons' names.
fn controls_kind(ui: &mut Ui, frame: &Frame, page: &mut crate::controls_page::Page) {
    use crate::pad::PadKind;
    let kind = page.kind();
    for (index, (shown, name)) in [
        (PadKind::Xbox, "XBOX"),
        (PadKind::PlayStation, "PLAYSTATION"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = frame.rect(
            kit::MARGIN + index as f32 * (156.0 + kit::GAP),
            CONTROLS_SEGMENTS_TOP,
            156.0,
            kit::GLASS_HEIGHT,
        );
        if segment(ui, ("touch-controls-kind", name), rect, name, kind == shown) && kind != shown {
            page.shown = Some(shown);
        }
    }
}

/// BUTTONS' segments under the pad: FIRST LAYER / SECOND LAYER (VIEW HELD),
/// the layer the drawing shows (the desktop's radios).
fn controls_layer(ui: &mut Ui, frame: &Frame, page: &mut crate::controls_page::Page) {
    use crate::pad_bindings::{Layer, MODIFIER};
    let second = format!(
        "SECOND LAYER ({} HELD)",
        MODIFIER.name(page.kind()).to_uppercase()
    );
    let mut x = kit::MARGIN;
    for (layer, name, w) in [
        (Layer::First, "FIRST LAYER", 112.0),
        (
            Layer::Second,
            second.as_str(),
            CONTROLS_LEFT_WIDTH - 112.0 - kit::GAP,
        ),
    ] {
        let rect = frame.rect(x, CONTROLS_SEGMENTS_TOP, w, kit::GLASS_HEIGHT);
        x += w + kit::GAP;
        if segment(
            ui,
            ("touch-controls-layer", name),
            rect,
            name,
            page.layer == layer,
        ) {
            page.layer = layer;
        }
    }
}

/// **SETTINGS' rows** (the board's artboard): the desktop's six sliders as
/// steppers, its three checkboxes as switch rows, and the head tracking
/// row's switch, address and APPLY. Saved as the desktop saves: at once for
/// a step, a typed figure or a switch.
fn controls_settings(ui: &mut Ui, page: &mut crate::controls_page::Page) {
    use crate::pad_bindings::{PadSettings, ThrottleModel};
    let mut settings = page.controls.settings;
    let mut save = false;
    for (label, value, range, step) in [
        (
            "Aim sensitivity, left and right",
            &mut settings.pan_sensitivity,
            PadSettings::SENSITIVITY,
            0.05,
        ),
        (
            "Aim sensitivity, up and down",
            &mut settings.tilt_sensitivity,
            PadSettings::SENSITIVITY,
            0.05,
        ),
        (
            "Left stick dead zone",
            &mut settings.left_dead_zone,
            PadSettings::DEAD_ZONE,
            0.01,
        ),
        (
            "Right stick dead zone",
            &mut settings.right_dead_zone,
            PadSettings::DEAD_ZONE,
            0.01,
        ),
        (
            "Trigger pull to fire",
            &mut settings.trigger_threshold,
            PadSettings::TRIGGER,
            0.05,
        ),
        (
            "Rumble (nought is off)",
            &mut settings.rumble,
            PadSettings::RUMBLE,
            0.05,
        ),
    ] {
        save |= controls_step(ui, label, value, range, step, 2);
    }
    let mut spring = settings.throttle == ThrottleModel::Spring;
    for (label, on) in [
        ("Invert the aim up and down", &mut settings.invert_aim_y),
        (
            "Swap the sticks (aim on the left)",
            &mut settings.swap_sticks,
        ),
        (
            "Throttle follows the stick (off: a lever that stays where it is left)",
            &mut spring,
        ),
    ] {
        if switch_row(ui, label, *on) {
            *on = !*on;
            save = true;
        }
    }
    settings.throttle = if spring {
        ThrottleModel::Spring
    } else {
        ThrottleModel::Lever
    };
    // **The shell's button pictures** (ADR 0303): the desktop's radios as
    // the row's four cells.
    {
        use crate::pad_bindings::ButtonPictures;
        let at = ButtonPictures::ALL
            .iter()
            .position(|choice| *choice == settings.button_pictures);
        if let Some(index) = choice_cells(
            ui,
            "Button pictures in the shell",
            &["AUTOMATIC", "XBOX", "PLAYSTATION", "OFF"],
            at,
        ) {
            settings.button_pictures = ButtonPictures::ALL[index];
            save = true;
        }
    }
    page.controls.settings = settings;
    save |= controls_head_tracking(ui, page);
    if save {
        page.save();
    }
    options_report_row(ui);
}

/// **The head tracking row** (ADR 0170), as the desktop's
/// (`head_tracking_row`): its switch, the address and port with APPLY
/// (applied by APPLY or by leaving the field changed; Escape gives the
/// typing up), what the check said (red when refused or not opened), what
/// to set in OpenTrack, and the lever where it flies over the row.
fn controls_head_tracking(ui: &mut Ui, page: &mut crate::controls_page::Page) -> bool {
    use crate::head_look::{self, Said};
    let mut save = false;
    if switch_row(
        ui,
        "Head tracking: OpenTrack's \"UDP over network\" output (from the next flight; Insert recentres)",
        page.controls.head.opentrack,
    ) {
        page.controls.head.opentrack = !page.controls.head.opentrack;
        page.head.ticked(&page.controls.head);
        save = true;
    }
    // The field, and APPLY under it (beside it, the pad never reached it:
    // a field keeps Left and Right, as co-op's SAY found).
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::hover());
    let place = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.top() + 8.0),
        egui::vec2(width - 24.0, kit::GLASS_HEIGHT),
    );
    let field = controls_field(
        ui,
        place,
        egui::Id::new("touch-controls-address"),
        "Address and port",
        &mut page.head.text,
        head_look::DEFAULT_ADDRESS,
    );
    let applied = controls_flow_button(
        ui,
        egui::Id::new("touch-controls-apply"),
        "APPLY",
        Some(CONTROLS_BUTTON),
    );
    let escaped = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
    let left_changed = field.lost_focus() && page.head.text.trim() != page.controls.head.address;
    if escaped {
        page.head.text.clone_from(&page.controls.head.address);
    } else if applied || left_changed {
        save |= page.head.apply(&mut page.controls.head);
    }
    match &page.head.said {
        Some(Said::Opens(text)) => {
            controls_note(ui, text, kit::size::BODY, Face::Body, palette::TEXT_MUTED);
        }
        Some(Said::Refused(text) | Said::WontOpen(text)) => {
            controls_note(ui, text, kit::size::BODY, Face::Body, palette::MONEY_NEG);
        }
        None => {}
    }
    controls_note(
        ui,
        &head_look::opentrack_side(&page.controls.head.address),
        kit::size::BODY,
        Face::Body,
        palette::TEXT_MUTED,
    );
    if let Some(lever) = std::env::var(head_look::OPENTRACK_LEVER)
        .ok()
        .filter(|v| !v.trim().is_empty())
    {
        controls_note(
            ui,
            &format!(
                "{}={lever} is set: it flies over this row for this run.",
                head_look::OPENTRACK_LEVER
            ),
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
    }
    if std::mem::take(&mut page.head.reveal) {
        show_in_scroll(ui.ctx(), rect.y_range());
    }
    save
}

/// **BUTTONS' rows** (decision 8: a row per action; a press starts the
/// wait for a pad button, as today): the desktop's words over them (the
/// wait's, in the reading amber), then each action's row with its button
/// and CLEAR when it has one.
fn controls_actions(ui: &mut Ui, page: &mut crate::controls_page::Page) {
    use crate::pad_bindings::{MODIFIER, PadAction};
    let kind = page.kind();
    match page.capturing {
        Some(action) => controls_note(
            ui,
            &format!(
                "Press a button for {}; hold {} first for the second layer. Menu cancels.",
                action.label(),
                MODIFIER.name(kind)
            ),
            kit::size::BODY,
            Face::Body,
            palette::AMBER,
        ),
        None => controls_note(
            ui,
            &format!(
                "Each button holds one action a layer; a rebind moves it. Hold {} for the second layer; a tap of it alone is its own action. Press a row to rebind it.",
                MODIFIER.name(kind)
            ),
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        ),
    }
    let context = ui.ctx().clone();
    for (index, action) in PadAction::ALL.into_iter().enumerate() {
        let bound = page.binding_text(action);
        let waiting = page.capturing == Some(action);
        let width = ui.available_width();
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(width, kit::ROW_TWO), egui::Sense::hover());
        let id = egui::Id::new(("touch-controls-action", action.label()));
        let row = ui::follow_focus(ui.interact(rect, id, egui::Sense::click()));
        row.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, action.label())
        });
        if index == 0 {
            kit::page_start(&context, id);
        }
        kit::ring_inside(&context, id);
        controls_scroll_in(&context, id, rect);
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let white = |a: u8| egui::Color32::from_white_alpha(a);
        let fill = if row.is_pointer_button_down_on() {
            white(36)
        } else if waiting {
            let amber = palette::AMBER;
            egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 26)
        } else {
            white(8)
        };
        painter.rect_filled(rect, 0.0, fill);
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
            0.0,
            white(26),
        );
        if waiting {
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                0.0,
                kit::colour(palette::AMBER),
            );
        }
        let clear = egui::Rect::from_min_size(
            egui::pos2(
                rect.right() - 12.0 - CONTROLS_BUTTON,
                rect.center().y - 24.0,
            ),
            egui::vec2(CONTROLS_BUTTON, kit::GLASS_HEIGHT),
        );
        let cy = rect.center().y;
        let value_right = clear.left() - 12.0;
        let (value, ink) = if waiting {
            ("WAITING".to_owned(), palette::AMBER)
        } else {
            match &bound {
                Some(text) => (text.clone(), palette::AMBER),
                None => ("\u{2014}".to_owned(), palette::TEXT_MUTED),
            }
        };
        let value_rect = line_mid(
            &painter,
            value_right,
            cy,
            &value,
            kit::size::DATA,
            Face::Mono,
            0.0,
            ink,
            true,
        );
        let label_clip = painter.with_clip_rect(egui::Rect::from_min_max(
            rect.min,
            egui::pos2(value_rect.left() - 12.0, rect.bottom()),
        ));
        line_mid(
            &label_clip,
            rect.left() + 12.0,
            cy,
            action.label(),
            OPTION_LABEL,
            Face::Condensed,
            0.0,
            palette::TEXT,
            false,
        );
        if bound.is_some() {
            let clear_id = id.with("clear");
            if kit::button(ui, clear_id, clear, "CLEAR", Kind::Glass, true).clicked() {
                page.controls.unbind(action);
                page.save();
            }
            controls_scroll_in(&context, clear_id, rect);
        }
        if row.clicked() {
            page.capture(action);
        }
    }
}

/// **The Controls tab's part of the bottom bar**, drawn after BACK: the
/// page's last word (a typed figure refused, in red; else what the save or
/// the page said; on SETTINGS with nothing said, the board's hint), and on
/// BUTTONS CANCEL while an action waits and RESET TO DEFAULTS.
fn controls_bar(ui: &mut Ui, frame: &Frame, bar: &kit::BottomBar) {
    let context = ui.ctx().clone();
    let buttons = controls_buttons(&context);
    let refused = context.data(|d| d.get_temp::<String>(egui::Id::new(CONTROLS_REFUSED)));
    crate::controls_page::with(|page| {
        let controller = page.flight.view == crate::controls_page::View::Controller;
        let mut right = 960.0 - kit::MARGIN;
        if controller && buttons {
            let reset = "RESET TO DEFAULTS";
            let w = kit::button_width(ui.painter(), reset, Kind::Glass);
            right -= w;
            if kit::button(
                ui,
                egui::Id::new("touch-controls-reset"),
                bar.button(right, w),
                reset,
                Kind::Glass,
                true,
            )
            .clicked()
            {
                page.reset_to_defaults();
            }
            if page.capturing.is_some() {
                right -= kit::GAP + CONTROLS_BUTTON;
                if kit::button(
                    ui,
                    egui::Id::new("touch-controls-cancel"),
                    bar.button(right, CONTROLS_BUTTON),
                    "CANCEL",
                    Kind::Glass,
                    true,
                )
                .clicked()
                {
                    page.capturing = None;
                }
            }
        }
        let (words, ink) = match (&refused, &page.status) {
            (Some(refused), _) => (refused.clone(), palette::MONEY_NEG),
            (None, Some(status)) => (status.clone(), palette::TEXT_BODY),
            (None, None) if controller && !buttons => {
                (CONTROLS_HINT.to_owned(), palette::TEXT_BODY)
            }
            (None, None) => (String::new(), palette::TEXT_BODY),
        };
        let left = kit::MARGIN + kit::BACK_WIDTH + 16.0;
        let width = right - 16.0 - left;
        let painter = ui.painter().clone();
        let galley = kit::text(
            &painter,
            &words,
            kit::size::BODY,
            Face::Body,
            0.0,
            Some(width),
        );
        let place = frame.bottom_rect(left, kit::BAR_BUTTON_TOP, width, kit::GLASS_HEIGHT);
        painter.with_clip_rect(place).galley(
            egui::pos2(place.left(), place.center().y - galley.size().y * 0.5),
            galley,
            kit::colour(ink),
        );
    });
}

// ------------------------------------------------- Controls, FLIGHT DEVICES

/// **FLIGHT DEVICES** (decision 8: its device list, REBIND, CLEAR, BIND:
/// MOVE THE CONTROL, LEARN RANGE, FULL RANGE, APPLY, SAVE, LOAD, EXPORT and
/// the profile name at 48; its radios segments, its sliders steppers):
/// the devices in the left column (320), the picked one's bindings in the
/// rows (584), each a scroll. Binding stays by moving the control: there
/// is no touch way to bind one, by design.
fn controls_devices(ui: &mut Ui, frame: &Frame, page: &mut crate::controls_page::Page) {
    let height = OPTION_ROWS_BOTTOM - CONTROLS_TOP + frame.extra();
    let left = frame.rect(kit::MARGIN, CONTROLS_TOP, CONTROLS_LEFT_WIDTH, height);
    let right = frame.rect(CONTROLS_RIGHT, CONTROLS_TOP, CONTROLS_RIGHT_WIDTH, height);
    scroll_region(ui, left, "touch-controls-devices", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        controls_device_list(ui, page);
    });
    // Each mode keeps its own offset, including a prompt opened from a distant row.
    let pane = if page.flight.picking {
        "touch-actions"
    } else if page.flight.capture.is_some()
        || page.flight.learning.is_some()
        || page.flight.conflict.is_some()
    {
        "touch-capture"
    } else {
        "touch-controls-bindings"
    };
    scroll_region(ui, right, pane, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        controls_bindings(ui, page);
    });
    // The pad starts on the first device (a row stepper of the columns
    // named itself first in the pass).
    if let Some(first) = page.device_rows().first() {
        kit::page_start(
            ui.ctx(),
            egui::Id::new(("touch-controls-device", first.identity.as_str())),
        );
    }
}

/// The devices' column: where the bindings come from, a row a device, and
/// the picked one's identity, profiles and live view.
fn controls_device_list(ui: &mut Ui, page: &mut crate::controls_page::Page) {
    use crate::devices::bindings::Source;
    let (source, ink) = match &page.flight.source {
        Some(source) if source.failed() => (source.line(), palette::MONEY_NEG),
        Some(source @ Source::Lever { .. }) => (
            format!(
                "{}: it flies over the page's bindings for this run.",
                source.line()
            ),
            palette::TEXT_MUTED,
        ),
        _ => (
            match page.controls.bindings.len() {
                0 => "No device bindings yet: APPLY a profile, or bind a control by moving it."
                    .to_owned(),
                n => format!(
                    "{n} binding(s) in the controls file; a change flies from the next mission."
                ),
            },
            palette::TEXT_MUTED,
        ),
    };
    controls_note(ui, &source, kit::size::BODY, Face::Body, ink);
    let rows = page.device_rows();
    if rows.is_empty() {
        controls_note(
            ui,
            "No flight device is connected. Sticks, throttles, pedals and panels are listed here as they are plugged in; a game controller is the CONTROLLER page's.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
    }
    let context = ui.ctx().clone();
    for row in &rows {
        let selected = page.flight.selected.as_deref() == Some(row.identity.as_str());
        let counts = page
            .flight
            .devices
            .iter()
            .find(|d| d.identity == row.identity)
            .map_or_else(
                || "unplugged".to_owned(),
                |d| {
                    format!(
                        "{} axes, {} buttons, {} hats",
                        d.axes.len(),
                        d.buttons.len(),
                        d.hats.len()
                    )
                },
            );
        let width = ui.available_width();
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(width, kit::ROW_TWO), egui::Sense::hover());
        let id = egui::Id::new(("touch-controls-device", row.identity.as_str()));
        let sub = format!("{counts}; {} bound", row.bindings);
        let pressed = row_two(
            ui,
            id,
            rect,
            row_title(
                &row.name,
                if row.connected {
                    palette::TEXT
                } else {
                    palette::TEXT_DISABLED
                },
            ),
            mono_sub(&sub, palette::TEXT_MUTED),
            selected,
        )
        .clicked();
        controls_scroll_in(&context, id, rect);
        if pressed {
            page.flight.selected = Some(row.identity.clone());
            page.flight.row = None;
        }
    }
    let picked = page.flight.selected.clone();
    let Some(row) = rows
        .iter()
        .find(|r| picked.as_deref() == Some(r.identity.as_str()))
    else {
        return;
    };
    controls_note(
        ui,
        &super::devices_page::identity_text(&row.identity),
        kit::size::LABEL,
        Face::Mono,
        palette::TEXT_MUTED,
    );
    if let Some(profile) = &row.profile {
        controls_note(
            ui,
            &format!(
                "Started from: {}.",
                super::devices_page::profile_label(profile)
            ),
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
    }
    let Some(device) = page.selected_device().cloned() else {
        controls_note(
            ui,
            "Unplugged: its bindings are kept for when it comes back.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
        return;
    };
    controls_profiles(ui, page, &device);
    controls_live(ui, page, &device);
}

/// **A choice stepped through** (the desktop's `<` `>` chooser): the row's
/// label (fixed, so the pad's focus stays on it), the choice on its second
/// line, its stepper the place in the list. Answers the index after a step.
fn controls_chooser(ui: &mut Ui, label: &str, choice: &str, index: usize, count: usize) -> usize {
    if count == 0 {
        return index;
    }
    next_row_sub(ui.ctx(), Some((choice.to_owned(), false)));
    let words = format!("{} / {count}", index + 1);
    match step_row(ui, label, &words, true, true) {
        Some(by) if by < 0 => (index + count - 1) % count,
        Some(_) => (index + 1) % count,
        None => index,
    }
}

/// The picked device's profiles (the desktop's `profiles`): a default one
/// applied, the player's own saved, loaded and exported.
fn controls_profiles(
    ui: &mut Ui,
    page: &mut crate::controls_page::Page,
    device: &crate::devices::DeviceSnapshot,
) {
    use crate::devices::profiles::Profile;
    let original = Profile::for_device(device);
    let enhanced = page.enhanced_choice_for(&device.identity);
    let started = page
        .controls
        .devices
        .iter()
        .find(|k| k.identity == device.identity)
        .and_then(|k| k.profile.as_deref())
        .and_then(Profile::from_name);
    // The desktop's chooser's own memory, so both pages show one pick.
    let id = egui::Id::new(("device-profile", device.identity.as_str()));
    let pick = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or_else(|| {
        started
            .or(original)
            .and_then(|p| Profile::ALL.iter().position(|q| *q == p))
            .unwrap_or(0)
    });
    let pick = controls_chooser(
        ui,
        "Profile",
        Profile::ALL[pick].label(),
        pick,
        Profile::ALL.len(),
    );
    ui.data_mut(|d| d.insert_temp(id, pick));
    if controls_flow_button(
        ui,
        egui::Id::new("touch-controls-apply-profile"),
        "APPLY: REPLACES ITS BINDINGS",
        None,
    ) {
        page.apply_profile(&device.identity, Profile::ALL[pick]);
    }
    controls_note(
        ui,
        &format!(
            "{} {}",
            match original {
                Some(profile) => format!(
                    "The original would give it the {} (by its name, or what it has);",
                    profile.label()
                ),
                None => "The original gave a head tracker no profile;".to_owned(),
            },
            match enhanced {
                Some(profile) => format!(
                    "Enhanced, the {} (with the devices connected now).",
                    profile.label()
                ),
                None =>
                    "Enhanced gives a head tracker, or a device with no control, none.".to_owned(),
            }
        ),
        kit::size::BODY,
        Face::Body,
        palette::TEXT_MUTED,
    );
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::hover());
    let place = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.top() + 4.0),
        egui::vec2(width - 24.0, kit::GLASS_HEIGHT),
    );
    controls_field(
        ui,
        place,
        egui::Id::new("touch-controls-profile-name"),
        "Profile name",
        &mut page.flight.profile_name,
        "",
    );
    let half = (width - 24.0 - kit::GAP) * 0.5;
    match controls_flow_buttons(ui, "touch-controls-profile", &["SAVE", "EXPORT"], half) {
        Some(0) => {
            let name = page.flight.profile_name.clone();
            page.save_profile(&device.identity, &name);
        }
        Some(_) => {
            let name = page.flight.profile_name.clone();
            page.export_profile(&device.identity, &name);
        }
        None => {}
    }
    let saved = page.saved_profiles();
    if !saved.is_empty() {
        let id = egui::Id::new("device-saved-profile");
        let index = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0) % saved.len();
        let index = controls_chooser(ui, "Saved", &saved[index], index, saved.len());
        ui.data_mut(|d| d.insert_temp(id, index));
        if controls_flow_button(ui, egui::Id::new("touch-controls-load"), "LOAD", None) {
            page.load_profile(&device.identity, &saved[index]);
        }
    }
}

/// **The live view** (the desktop's `live_view`), painted: each axis's
/// bar, each button and hat lit while held; HIDE / SHOW and BOUND ONLY /
/// ALL CONTROLS as the desktop's.
fn controls_live(
    ui: &mut Ui,
    page: &mut crate::controls_page::Page,
    device: &crate::devices::DeviceSnapshot,
) {
    controls_note(
        ui,
        &format!(
            "Live: {} axes, {} buttons, {} hats",
            device.axes.len(),
            device.buttons.len(),
            device.hats.len()
        ),
        kit::size::BODY,
        Face::Body,
        palette::TEXT,
    );
    let folded = page.flight.live_folded;
    let only = page.flight.bound_only;
    let width = ui.available_width();
    let half = (width - 24.0 - kit::GAP) * 0.5;
    let labels: Vec<&str> = if folded {
        vec!["SHOW"]
    } else {
        vec!["HIDE", if only { "ALL CONTROLS" } else { "BOUND ONLY" }]
    };
    match controls_flow_buttons(ui, "touch-controls-live", &labels, half) {
        Some(0) => page.flight.live_folded = !folded,
        Some(_) => page.flight.bound_only = !only,
        None => {}
    }
    if page.flight.live_folded {
        return;
    }
    let bound = page.bound_controls(&device.identity);
    let shown = |group: usize, count: usize| -> Vec<usize> {
        if page.flight.bound_only {
            bound[group]
                .iter()
                .copied()
                .filter(|i| *i < count)
                .collect()
        } else {
            (0..count).collect()
        }
    };
    let (axes, buttons, hats) = (
        shown(0, device.axes.len()),
        shown(1, device.buttons.len()),
        shown(2, device.hats.len()),
    );
    if page.flight.bound_only && axes.is_empty() && buttons.is_empty() && hats.is_empty() {
        controls_note(
            ui,
            "Nothing on it is bound.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
    }
    let painter = ui.painter().clone();
    for i in &axes {
        let value = device.axes[*i];
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
        line_mid(
            &painter,
            rect.left() + 12.0,
            rect.center().y,
            &format!("Axis {}", i + 1),
            kit::size::LABEL,
            Face::Mono,
            0.0,
            palette::TEXT,
            false,
        );
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 72.0, rect.center().y - 6.0),
            egui::vec2(width - 72.0 - 72.0, 12.0),
        );
        controls_axis_bar(&painter, bar, value);
        line_mid(
            &painter,
            rect.right() - 12.0,
            rect.center().y,
            &format!("{value:+.2}"),
            kit::size::LABEL,
            Face::Mono,
            0.0,
            palette::TEXT,
            true,
        );
    }
    if !buttons.is_empty() {
        let per_row = 10;
        let size = 24.0;
        let rows = buttons.len().div_ceil(per_row);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(width, rows as f32 * (size + 4.0) + 8.0),
            egui::Sense::hover(),
        );
        for (at, i) in buttons.iter().enumerate() {
            let held = device.buttons[*i];
            let cell = egui::Rect::from_min_size(
                rect.min
                    + egui::vec2(
                        12.0 + (at % per_row) as f32 * (size + 4.0),
                        4.0 + (at / per_row) as f32 * (size + 4.0),
                    ),
                egui::vec2(size, size),
            );
            painter.rect_filled(
                cell,
                3.0,
                kit::colour(if held {
                    palette::AMBER
                } else {
                    palette::ROW_DISABLED
                }),
            );
            let number = kit::text(
                &painter,
                &(i + 1).to_string(),
                kit::size::LABEL,
                Face::Mono,
                0.0,
                None,
            );
            painter.galley(
                cell.center() - number.size() * 0.5,
                number,
                kit::colour(if held {
                    palette::ON_AMBER
                } else {
                    palette::TEXT_MUTED
                }),
            );
        }
    }
    if !hats.is_empty() {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 48.0), egui::Sense::hover());
        for (at, i) in hats.iter().enumerate() {
            let hat = &device.hats[*i];
            let left = rect.left() + 12.0 + at as f32 * 112.0;
            line_mid(
                &painter,
                left,
                rect.center().y,
                &format!("Hat {}", i + 1),
                kit::size::LABEL,
                Face::Mono,
                0.0,
                palette::TEXT,
                false,
            );
            let square = egui::Rect::from_min_size(
                egui::pos2(left + 52.0, rect.center().y - 18.0),
                egui::vec2(36.0, 36.0),
            );
            painter.rect_stroke(
                square,
                4.0,
                egui::Stroke::new(1.0, kit::colour(palette::TEXT_MUTED)),
                egui::StrokeKind::Inside,
            );
            let [x, y] = match hat {
                crate::devices::Hat::Centre => [0.0, 0.0],
                crate::devices::Hat::North => [0.0, -1.0],
                crate::devices::Hat::NorthEast => [1.0, -1.0],
                crate::devices::Hat::East => [1.0, 0.0],
                crate::devices::Hat::SouthEast => [1.0, 1.0],
                crate::devices::Hat::South => [0.0, 1.0],
                crate::devices::Hat::SouthWest => [-1.0, 1.0],
                crate::devices::Hat::West => [-1.0, 0.0],
                crate::devices::Hat::NorthWest => [-1.0, -1.0],
            };
            painter.circle_filled(
                square.center() + egui::vec2(x, y) * 11.0,
                5.0,
                kit::colour(if *hat == crate::devices::Hat::Centre {
                    palette::TEXT_MUTED
                } else {
                    palette::AMBER
                }),
            );
        }
    }
}

/// An axis's bar, -1..1 about its centre (the desktop's `axis_bar`,
/// painted at `rect`).
fn controls_axis_bar(painter: &egui::Painter, rect: egui::Rect, value: f32) {
    painter.rect_filled(rect, 2.0, kit::colour(palette::ROW_DISABLED));
    let centre = rect.center().x;
    let x = centre + value.clamp(-1.0, 1.0) * rect.width() * 0.5;
    let fill = egui::Rect::from_x_y_ranges(centre.min(x)..=centre.max(x), rect.y_range());
    painter.rect_filled(fill, 2.0, kit::colour(palette::AMBER));
    painter.line_segment(
        [
            egui::pos2(centre, rect.top()),
            egui::pos2(centre, rect.bottom()),
        ],
        egui::Stroke::new(1.0, kit::colour(palette::TEXT_MUTED)),
    );
}

/// **The bindings' rows** (the desktop's `bindings_panel`): what waits for
/// the player, the open binding's settings, the picked device's bindings
/// grouped by the kind of control, and the add row with BIND: MOVE THE
/// CONTROL.
fn controls_bindings(ui: &mut Ui, page: &mut crate::controls_page::Page) {
    use crate::controls_page::{Answer, Group};
    if page.flight.picking {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.), egui::Sense::hover());
        controls_field(
            ui,
            rect.shrink2(egui::vec2(12., 4.)),
            egui::Id::new("touch-action-search"),
            "Find an action",
            &mut page.flight.search,
            "Search",
        );
        if controls_flow_button(ui, egui::Id::new("touch-action-back"), "CANCEL", None) {
            page.flight.picking = false;
        }
        let matches = page.action_matches();
        if matches.is_empty() {
            controls_note(
                ui,
                "No matching actions.",
                kit::size::BODY,
                Face::Body,
                palette::TEXT_MUTED,
            );
        }
        for action in matches {
            if controls_flow_button(
                ui,
                egui::Id::new(("touch-action", action.name())),
                action.label(),
                None,
            ) {
                page.choose_action(action);
            }
        }
        return;
    }
    let status = page.status.clone().unwrap_or_default();
    if page.flight.capture.is_some() {
        controls_note(ui, &status, kit::size::BODY, Face::Body, palette::AMBER);
        if controls_flow_buttons(ui, "touch-controls-wait", &["CANCEL"], CONTROLS_BUTTON).is_some()
        {
            page.cancel_wait();
        }
    } else if page.flight.conflict.is_some() {
        controls_note(ui, &status, kit::size::BODY, Face::Body, palette::AMBER);
        match controls_flow_buttons(
            ui,
            "touch-controls-conflict",
            &["REPLACE", "KEEP BOTH", "CANCEL"],
            128.0,
        ) {
            Some(0) => page.answer(Answer::Replace),
            Some(1) => page.answer(Answer::Both),
            Some(_) => page.answer(Answer::Cancel),
            None => {}
        }
    } else if let Some(learning) = page.flight.learning {
        controls_note(ui, &status, kit::size::BODY, Face::Body, palette::AMBER);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
        let painter = ui.painter().clone();
        controls_axis_bar(
            &painter,
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + 12.0, rect.center().y - 6.0),
                egui::vec2(240.0, 12.0),
            ),
            page.raw_of(learning.index).unwrap_or(0.0),
        );
        line_mid(
            &painter,
            rect.left() + 264.0,
            rect.center().y,
            &format!("seen {:+.3} to {:+.3}", learning.low, learning.high),
            kit::size::DATA,
            Face::Mono,
            0.0,
            palette::TEXT,
            false,
        );
        match controls_flow_buttons(
            ui,
            "touch-controls-learn",
            &["DONE", "SKIP"],
            CONTROLS_BUTTON,
        ) {
            Some(0) => page.finish_learning(),
            Some(_) => page.skip_learning(),
            None => {}
        }
    } else if !status.is_empty() {
        controls_note(
            ui,
            &status,
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
    }
    let Some(identity) = page.flight.selected.clone() else {
        controls_note(
            ui,
            "Pick a device on the left.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
        return;
    };
    if page.flight.capture.is_some()
        || page.flight.learning.is_some()
        || page.flight.conflict.is_some()
    {
        return;
    }
    if controls_flow_button(ui, egui::Id::new("touch-choose"), "CHOOSE ACTION", None) {
        page.flight.picking = true;
    }
    if let Some(action) = page.flight.adding {
        controls_note(
            ui,
            action.label(),
            kit::size::BODY,
            Face::Body,
            palette::AMBER,
        );
        if controls_flow_button(ui, egui::Id::new("touch-controls-bind"), "BIND INPUT", None) {
            page.bind_by_moving(action);
        }
    }
    let indices = page.bindings_of(&identity);
    if let Some(row) = page.flight.row
        && row < page.controls.bindings.len()
    {
        controls_binding_settings(ui, page, row);
    }
    if indices.is_empty() {
        controls_note(
            ui,
            "Nothing bound. APPLY a profile, or choose an action and select BIND INPUT.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
    }
    let context = ui.ctx().clone();
    for group in Group::ALL {
        let rows: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|i| Group::of(page.controls.bindings[*i].control) == group)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let folded = page.flight.folded[group.index()];
        // The group's line: its name and count, and SHOW / HIDE.
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::hover());
        line_mid(
            ui.painter(),
            rect.left() + 12.0,
            rect.center().y,
            &format!("{} ({})", group.label(), rows.len()),
            kit::size::LABEL,
            Face::CondensedLight,
            0.12,
            palette::AMBER_DIM,
            false,
        );
        let fold = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 12.0 - CONTROLS_BUTTON, rect.top() + 4.0),
            egui::vec2(CONTROLS_BUTTON, kit::GLASS_HEIGHT),
        );
        let fold_id = egui::Id::new(("touch-controls-fold", group.label()));
        if kit::button(
            ui,
            fold_id,
            fold,
            if folded { "SHOW" } else { "HIDE" },
            Kind::Glass,
            true,
        )
        .clicked()
        {
            page.flight.folded[group.index()] = !folded;
        }
        controls_scroll_in(&context, fold_id, fold);
        if folded {
            continue;
        }
        for index in rows {
            controls_binding_row(ui, page, index);
        }
    }
    controls_note(
        ui,
        "A hat bound to nothing glances (Classic) or looks about (Enhanced) as the preset does; bind its four directions to anything, glances among them.",
        kit::size::BODY,
        Face::Body,
        palette::TEXT_MUTED,
    );
}

/// **One binding's row**: the control and its action (with its mode, and
/// "bound twice" in red), its output now, and SETTINGS (CLOSE when open),
/// REBIND and CLEAR, each the desktop's.
fn controls_binding_row(ui: &mut Ui, page: &mut crate::controls_page::Page, index: usize) {
    let binding = page.controls.bindings[index].clone();
    let twice = !page.conflicts_of(index).is_empty();
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 64.0), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let open = page.flight.row == Some(index);
    let amber = palette::AMBER;
    painter.rect_filled(
        rect,
        0.0,
        if open {
            egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 26)
        } else {
            egui::Color32::from_white_alpha(8)
        },
    );
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        egui::Color32::from_white_alpha(26),
    );
    // SETTINGS, REBIND and CLEAR at the row's right.
    let labels = [if open { "CLOSE" } else { "SETTINGS" }, "REBIND", "CLEAR"];
    let mut x = rect.right() - 12.0;
    let mut asked = None;
    for (at, label) in labels.iter().enumerate().rev() {
        let w = CONTROLS_BUTTON;
        x -= w;
        let place = egui::Rect::from_min_size(
            egui::pos2(x, rect.center().y - 24.0),
            egui::vec2(w, kit::GLASS_HEIGHT),
        );
        x -= kit::GAP;
        let id = egui::Id::new(("touch-controls-binding", index, at));
        if kit::button(ui, id, place, label, Kind::Glass, true).clicked() {
            asked = Some(at);
        }
        controls_scroll_in(ui.ctx(), id, rect);
    }
    let text_right = x - 4.0;
    let clip = painter.with_clip_rect(egui::Rect::from_min_max(
        rect.min,
        egui::pos2(text_right, rect.bottom()),
    ));
    let top = rect.top() + 8.0;
    let first = line(
        &clip,
        egui::pos2(rect.left() + 12.0, top),
        &format!(
            "{}: {}{}",
            binding.control.label(),
            binding.action.label(),
            super::devices_page::mode_word(&binding)
        ),
        OPTION_LABEL,
        Face::Condensed,
        0.0,
        palette::TEXT,
        None,
    );
    let below = first.bottom() + 6.0;
    match super::devices_page::output(page, index) {
        Some(value) => controls_axis_bar(
            &clip,
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + 12.0, below + 2.0),
                egui::vec2(140.0, 10.0),
            ),
            value,
        ),
        None => {
            let on = super::devices_page::held(page, &binding);
            line(
                &clip,
                egui::pos2(rect.left() + 12.0, below),
                if on { "held" } else { "-" },
                kit::size::LABEL,
                Face::Mono,
                0.0,
                if on {
                    palette::AMBER
                } else {
                    palette::TEXT_MUTED
                },
                None,
            );
        }
    }
    if twice {
        line(
            &clip,
            egui::pos2(rect.left() + 164.0, below),
            "bound twice",
            kit::size::LABEL,
            Face::Body,
            0.0,
            palette::MONEY_NEG,
            None,
        );
    }
    match asked {
        Some(0) => page.flight.row = if open { None } else { Some(index) },
        Some(1) => page.rebind_by_moving(index),
        Some(_) => page.clear_binding(index),
        None => {}
    }
}

/// **One binding's settings** (the desktop's `settings`): for an axis its
/// mode as cells, invert, the dead zone, saturation, curve, a lever's
/// reverse zone and a held axis's threshold as steppers, the reverse zone's
/// switch and its range with LEARN RANGE and FULL RANGE; for a button or a
/// hat's direction which way it moves its axis. Kept and saved by the
/// desktop's own rule (`devices_page::keep_settings`).
fn controls_binding_settings(ui: &mut Ui, page: &mut crate::controls_page::Page, index: usize) {
    use crate::devices::bindings::{
        Action, AxisTarget, CURVE, Control, DEAD_ZONE, Mode, REVERSE_ZONE, SATURATION,
    };
    let mut binding = page.controls.bindings[index].clone();
    let before = binding.clone();
    let mut save = false;
    heading_row(
        ui,
        &format!("{}: {}", binding.control.label(), binding.action.label()),
    );
    if matches!(binding.control, Control::Axis(_)) {
        if let Action::Axis(target) = binding.action {
            let (labels, modes): (&[&str], &[Mode]) = if target == AxisTarget::LegsTurn {
                (&["RATE"], &[Mode::Rate])
            } else {
                (&["RATE", "ABSOLUTE"], &[Mode::Rate, Mode::Absolute])
            };
            next_row_sub(
                ui.ctx(),
                Some((
                    "Rate: deflection moves it. Absolute: position sets it.".to_owned(),
                    false,
                )),
            );
            let at = modes.iter().position(|m| *m == binding.mode);
            if let Some(chosen) = choice_cells(ui, "Mode", labels, at) {
                binding.mode = modes[chosen];
                save = true;
            }
        }
        if switch_row(ui, "Invert", binding.shape.invert) {
            binding.shape.invert = !binding.shape.invert;
            save = true;
        }
        let lever = binding.is_lever();
        save |= controls_step(
            ui,
            if lever {
                "Dead zone at idle"
            } else {
                "Dead zone about the centre"
            },
            &mut binding.shape.dead_zone,
            DEAD_ZONE,
            0.01,
            3,
        );
        save |= controls_step(
            ui,
            "Saturation (the end reached at)",
            &mut binding.shape.saturation,
            SATURATION,
            0.01,
            3,
        );
        save |= controls_step(
            ui,
            "Curve (1 straight)",
            &mut binding.shape.curve,
            CURVE,
            0.05,
            3,
        );
        if lever && let Some(zone) = &mut binding.shape.reverse_below {
            save |= controls_step(
                ui,
                "Reverse zone (of the lever's travel)",
                zone,
                REVERSE_ZONE,
                0.01,
                3,
            );
        }
        if matches!(binding.mode, Mode::Held | Mode::OneShot) {
            save |= controls_step(
                ui,
                "Held past",
                &mut binding.threshold,
                0.05..=0.95,
                0.05,
                3,
            );
        }
        if lever {
            let zone = binding.shape.reverse_below.is_some();
            if switch_row(ui, "Reverse zone at the bottom of the lever", zone) {
                binding.shape.reverse_below = (!zone).then_some(0.15);
                save = true;
            }
        }
        controls_note(
            ui,
            &match binding.shape.range {
                Some([low, high]) => format!("Range learned: {low:+.3} to {high:+.3}"),
                None => "Range: the device's full travel".to_owned(),
            },
            kit::size::DATA,
            Face::Mono,
            palette::TEXT,
        );
        let labels: &[&str] = if binding.shape.range.is_some() {
            &["LEARN RANGE", "FULL RANGE"]
        } else {
            &["LEARN RANGE"]
        };
        match controls_flow_buttons_at(ui, "touch-controls-range", labels, 160.0, true) {
            Some(0) => page.start_learning(index),
            Some(_) => {
                binding.shape.range = None;
                save = true;
            }
            None => {}
        }
    } else {
        controls_note(
            ui,
            "A button or a hat's direction: held or pressed, no shaping.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        );
        if binding.mode == Mode::Buttons {
            let at = if binding.direction > 0.0 { 0 } else { 1 };
            if let Some(chosen) =
                choice_cells(ui, "Moves it", &["UP OR RIGHT", "DOWN OR LEFT"], Some(at))
            {
                binding.direction = if chosen == 0 { 1.0 } else { -1.0 };
                save = true;
            }
        }
    }
    super::devices_page::keep_settings(page, index, &before, binding, save);
}

// ------------------------------------------------- Options, REPORT A PROBLEM

/// **REPORT A PROBLEM** (ADR 0195) at the foot of each Options tab's rows,
/// as the board draws a row that opens a page: the kit's two-line row (its
/// name, what it does) with the arrow at its right, a pad stop. A press is
/// the desktop's (`reporting::report_from_menu`: the problem report made
/// beside the logs and its folder opened); what it made, or why not, under
/// the row; the report form (a relay configured) the desktop's own.
fn options_report_row(ui: &mut Ui) {
    let width = ui.available_width();
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, kit::ROW_TWO), egui::Sense::hover());
    let id = egui::Id::new("touch-options-report");
    let pressed = row_two(
        ui,
        id,
        rect,
        row_title("REPORT A PROBLEM", palette::TEXT),
        mono_sub(
            "The problem report, made beside the logs; its folder opens",
            palette::TEXT_MUTED,
        ),
        false,
    )
    .clicked();
    line_mid(
        ui.painter(),
        rect.right() - 16.0,
        rect.center().y,
        ">",
        kit::STEPPER_GLYPH_SIZE,
        Face::Mono,
        0.0,
        palette::AMBER,
        true,
    );
    controls_scroll_in(ui.ctx(), id, rect);
    if pressed {
        crate::reporting::report_from_menu();
    }
    if let Some(text) = crate::reporting::menu_notice() {
        controls_note(ui, &text, kit::size::BODY, Face::Body, palette::TEXT_MUTED);
    }
    super::menu_pages::report_form(ui.ctx());
}
