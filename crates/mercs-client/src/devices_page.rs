// **The Controls page's FLIGHT DEVICES** (ADR 0110, phase 3; the plan's
// *The Controls page*): each connected device with a live view, binding by
// moving the control wanted, each axis's settings, a control bound twice
// shown and asked about, the default profiles and the player's own saved,
// loaded and exported. The state and every rule are `crate::controls_page`'s;
// this draws them and turns the clicks into its calls.

use super::*;
use crate::controls_page::{Answer, Group, Page, View};
use crate::devices::DeviceSnapshot;
use crate::devices::bindings::{
    Action, AxisTarget, Binding, CURVE, Control, DEAD_ZONE, Mode, REVERSE_ZONE, SATURATION, Source,
};
use crate::devices::profiles::Profile;

/// **The strip over the Controls page**: the pad's half or the flight
/// devices'.
pub(super) fn view_strip(ui: &mut Ui, page: &mut Page) {
    ui.horizontal(|ui| {
        for (view, text) in [
            (View::Controller, "CONTROLLER"),
            (View::FlightDevices, "FLIGHT DEVICES"),
            (View::KeyboardMouse, "KEYBOARD & MOUSE"),
        ] {
            let on = page.flight.view == view;
            let text = RichText::new(text).size(18.0).color(colour(if on {
                palette::TEXT_TITLE
            } else {
                palette::TEXT_MUTED
            }));
            if ui.selectable_label(on, text).clicked() && !on {
                show_view(page, view);
            }
            ui.add_space(12.0);
        }
    });
    ui.add_space(8.0);
}

/// **The other half of the page shown** (the strip's press, the desktop's
/// and the touch page's): what waited on the half left behind is given up.
pub(super) fn show_view(page: &mut Page, view: View) {
    page.flight.picking = false;
    page.flight.view = view;
    page.keyboard_mouse.cancel();
    page.status = None;
    page.capturing = None;
    page.flight.capture = None;
    page.flight.conflict = None;
    page.flight.learning = None;
}

/// **The flight devices' half**: the devices on the left, the picked one's
/// bindings on the right.
pub(super) fn flight_devices(ui: &mut Ui, page: &mut Page) {
    // Top-down, not the columns' justified layout: there a wrapped line is
    // spread letter by letter across the panel.
    let plain = egui::Layout::top_down(egui::Align::Min);
    // The outer page may be scrolled. Its remaining height changes with
    // scroll offset, so derive both viewports from the screen instead.
    let height = (ui.ctx().screen_rect().height() * 0.46).clamp(240., 560.);
    ui.columns(2, |columns| {
        panel(&mut columns[0], "Devices", |ui| {
            device_scroll(ui, "devices", height, |ui| {
                ui.with_layout(plain, |ui| devices_panel(ui, page));
            });
        });
        panel(&mut columns[1], "Bindings", |ui| {
            // The prompt must stay visible when rebinding a row far down the list.
            waiting(ui, page);
            if page.flight.picking {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut page.flight.search)
                            .hint_text("Find an action")
                            .desired_width(180.),
                    );
                    if glass(ui, "CANCEL") {
                        page.flight.picking = false;
                    }
                });
                device_scroll(ui, "flight-actions", height, |ui| {
                    let matches = page.action_matches();
                    if matches.is_empty() {
                        muted(ui, "No matching actions.");
                    }
                    for action in matches {
                        if ui
                            .selectable_label(Some(action) == page.flight.adding, action.label())
                            .clicked()
                        {
                            page.choose_action(action);
                        }
                    }
                });
                return;
            }
            if page.flight.selected.is_some()
                && page.flight.capture.is_none()
                && page.flight.conflict.is_none()
                && page.flight.learning.is_none()
            {
                ui.horizontal_wrapped(|ui| {
                    if glass(ui, "CHOOSE ACTION") {
                        page.flight.picking = true;
                    }
                    if let Some(action) = page.flight.adding {
                        body(ui, action.label());
                        if glass(ui, "BIND INPUT") {
                            page.bind_by_moving(action);
                        }
                    }
                });
            }
            let id = ("bindings", page.flight.selected.clone());
            device_scroll(ui, id, height, |ui| {
                ui.with_layout(plain, |ui| bindings_panel(ui, page));
            });
        });
    });
}

fn device_scroll(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    height: f32,
    body: impl FnOnce(&mut Ui),
) -> egui::Rect {
    egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .min_scrolled_height(height)
        .max_height(height)
        .show(ui, body)
        .inner_rect
}

/// A choice stepped through with `<` and `>`, as the pad steps it.
fn chooser(ui: &mut Ui, text: &str, index: &mut usize, count: usize) {
    if count == 0 {
        return;
    }
    ui.horizontal(|ui| {
        if glass(ui, "<") {
            *index = (*index + count - 1) % count;
        }
        data(ui, text);
        if glass(ui, ">") {
            *index = (*index + 1) % count;
        }
    });
}

pub(super) fn profile_label(name: &str) -> String {
    // The first-connect prompt's "none" (phase 5's second part).
    if name == crate::devices::prompt::NONE {
        return "none (left unbound when first connected)".to_owned();
    }
    match Profile::from_name(name) {
        Some(profile) => profile.label().to_owned(),
        None => name.strip_prefix("saved:").map_or_else(
            || name.to_owned(),
            |saved| format!("the saved profile {saved}"),
        ),
    }
}

/// What the page says of an identity: a twin's side as such, and a twin
/// numbered as found (the question not answered yet, or skipped), whose
/// bindings hold for this launch only.
pub(super) fn identity_text(identity: &str) -> String {
    for (suffix, side) in [("#left", "left"), ("#right", "right")] {
        if identity.ends_with(suffix) {
            return format!(
                "the {side} of identical sticks, told apart this launch by its trigger ({identity})"
            );
        }
    }
    if let Some((family, n)) = identity.rsplit_once('#')
        && family.starts_with("model:")
        && n.parse::<u32>().is_ok()
    {
        return format!(
            "identical stick {n} as found: pull the left stick's trigger when the main menu asks, \
             so each keeps its bindings by its side ({identity})"
        );
    }
    identity.to_owned()
}

/// **Where the flight's bindings come from**, first: a lever's file that is
/// missing or does not read is seen here in red, not only in a log; the
/// controls file's count is the page's own, as it changes.
fn source_line(ui: &mut Ui, page: &Page) {
    match &page.flight.source {
        Some(source) if source.failed() => {
            label(ui, &type_ramp::BODY, palette::DANGER, &source.line());
        }
        Some(source @ Source::Lever { .. }) => muted(
            ui,
            &format!(
                "{}: it flies over the page's bindings for this run.",
                source.line()
            ),
        ),
        _ => muted(
            ui,
            &match page.controls.bindings.len() {
                0 => "No device bindings yet: APPLY a profile, or bind a control by moving it."
                    .to_owned(),
                n => format!(
                    "{n} binding(s) in the controls file; a change flies from the next mission."
                ),
            },
        ),
    }
}

fn devices_panel(ui: &mut Ui, page: &mut Page) {
    source_line(ui, page);
    ui.add_space(8.0);
    let rows = page.device_rows();
    if rows.is_empty() {
        muted(
            ui,
            "No flight device is connected. Sticks, throttles, pedals and panels are listed here as they are plugged in; a game controller is the CONTROLLER page's.",
        );
    }
    // One line a device, so a desk of several (this PC's six vJoy devices,
    // all one name) leaves the picked one's live view and profiles in sight.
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
        ui.horizontal(|ui| {
            let text = RichText::new(&row.name)
                .size(17.0)
                .color(colour(if row.connected {
                    palette::TEXT
                } else {
                    palette::TEXT_DISABLED
                }));
            if ui.selectable_label(selected, text).clicked() {
                page.flight.selected = Some(row.identity.clone());
                page.flight.row = None;
            }
            muted(ui, &format!("{counts}; {} bound", row.bindings));
        });
    }
    let picked = page.flight.selected.clone();
    let Some(row) = rows
        .iter()
        .find(|r| picked.as_deref() == Some(r.identity.as_str()))
    else {
        return;
    };
    ui.add_space(10.0);
    muted(ui, &identity_text(&row.identity));
    if let Some(profile) = &row.profile {
        muted(ui, &format!("Started from: {}.", profile_label(profile)));
    }
    let Some(device) = page.selected_device().cloned() else {
        ui.add_space(8.0);
        muted(
            ui,
            "Unplugged: its bindings are kept for when it comes back.",
        );
        return;
    };
    // **The profile chooser before the live view** (phase 4, second part):
    // under a 6-axis 32-button stick's live view it was below the panel's
    // foot at 960x600, under a panel's 128 buttons far below; the live view
    // folds, and shows its bound controls alone on request.
    ui.add_space(8.0);
    profiles(ui, page, &device);
    ui.add_space(10.0);
    let bound = page.bound_controls(&device.identity);
    live_view(ui, page, &device, &bound);
}

/// An axis's bar, -1..1 about its centre, with an optional second mark.
fn axis_bar(ui: &mut Ui, value: f32, mark: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 12.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, colour(palette::ROW_DISABLED));
    let centre = rect.center().x;
    let x = |v: f32| centre + v.clamp(-1.0, 1.0) * rect.width() * 0.5;
    let fill =
        egui::Rect::from_x_y_ranges(centre.min(x(value))..=centre.max(x(value)), rect.y_range());
    painter.rect_filled(fill, 2.0, colour(palette::AMBER));
    painter.line_segment(
        [
            egui::pos2(centre, rect.top()),
            egui::pos2(centre, rect.bottom()),
        ],
        egui::Stroke::new(1.0, colour(palette::TEXT_MUTED)),
    );
    if let Some(mark) = mark {
        painter.line_segment(
            [
                egui::pos2(x(mark), rect.top() - 2.0),
                egui::pos2(x(mark), rect.bottom() + 2.0),
            ],
            egui::Stroke::new(2.0, colour(palette::AMBER_BRIGHT)),
        );
    }
}

/// **The live view**: each axis as a bar, each button and hat lit while
/// held; folded to its one line, or its bound controls alone (`bound`: the
/// axes', buttons' and hats' indices a binding names), on request.
fn live_view(ui: &mut Ui, page: &mut Page, device: &DeviceSnapshot, bound: &[Vec<usize>; 3]) {
    ui.horizontal(|ui| {
        body(
            ui,
            &format!(
                "Live: {} axes, {} buttons, {} hats",
                device.axes.len(),
                device.buttons.len(),
                device.hats.len()
            ),
        );
        let folded = page.flight.live_folded;
        if glass(ui, if folded { "SHOW" } else { "HIDE" }) {
            page.flight.live_folded = !folded;
        }
        let only = page.flight.bound_only;
        if !folded && glass(ui, if only { "ALL CONTROLS" } else { "BOUND ONLY" }) {
            page.flight.bound_only = !only;
        }
    });
    if page.flight.live_folded {
        return;
    }
    // The controls shown: every one, or those bound.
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
        muted(ui, "Nothing on it is bound.");
    }
    egui::Grid::new("device-axes")
        .num_columns(3)
        .show(ui, |ui| {
            for i in &axes {
                let value = device.axes[*i];
                data(ui, &format!("Axis {}", i + 1));
                axis_bar(ui, value, None);
                data(ui, &format!("{value:+.2}"));
                ui.end_row();
            }
        });
    if !buttons.is_empty() {
        let per_row = 16;
        let size = 22.0;
        let rows = buttons.len().div_ceil(per_row);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(per_row as f32 * (size + 4.0), rows as f32 * (size + 4.0)),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        for (cell_at, i) in buttons.iter().enumerate() {
            let (i, held) = (*i, &device.buttons[*i]);
            let at = rect.min
                + egui::vec2(
                    (cell_at % per_row) as f32 * (size + 4.0),
                    (cell_at / per_row) as f32 * (size + 4.0),
                );
            let cell = egui::Rect::from_min_size(at, egui::vec2(size, size));
            painter.rect_filled(
                cell,
                3.0,
                colour(if *held {
                    palette::AMBER
                } else {
                    palette::ROW_DISABLED
                }),
            );
            painter.text(
                cell.center(),
                egui::Align2::CENTER_CENTER,
                (i + 1).to_string(),
                egui::FontId::proportional(11.0),
                colour(if *held {
                    palette::ON_AMBER
                } else {
                    palette::TEXT_MUTED
                }),
            );
        }
    }
    if !hats.is_empty() {
        ui.horizontal(|ui| {
            for i in &hats {
                let (i, hat) = (*i, &device.hats[*i]);
                data(ui, &format!("Hat {}", i + 1));
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.0, colour(palette::TEXT_MUTED)),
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
                let dot = rect.center() + egui::vec2(x, y) * 11.0;
                painter.circle_filled(
                    dot,
                    5.0,
                    colour(if *hat == crate::devices::Hat::Centre {
                        palette::TEXT_MUTED
                    } else {
                        palette::AMBER
                    }),
                );
                ui.add_space(8.0);
            }
        });
    }
}

/// **The profiles**: a default one applied (Classic's four, then Enhanced's
/// seven, phase 4), the player's own saved, loaded and exported.
fn profiles(ui: &mut Ui, page: &mut Page, device: &DeviceSnapshot) {
    let original = Profile::for_device(device);
    let enhanced = page.enhanced_choice_for(&device.identity);
    // The chooser starts at the default profile the device started from,
    // else the original's choice.
    let started = page
        .controls
        .devices
        .iter()
        .find(|k| k.identity == device.identity)
        .and_then(|k| k.profile.as_deref())
        .and_then(Profile::from_name);
    let id = egui::Id::new(("device-profile", device.identity.as_str()));
    let mut pick = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or_else(|| {
        started
            .or(original)
            .and_then(|p| Profile::ALL.iter().position(|q| *q == p))
            .unwrap_or(0)
    });
    // On as few lines as it reads in (phase 4, second part): the chooser,
    // APPLY, and one line for both choices.
    ui.horizontal(|ui| {
        body(ui, "Profile");
        chooser(
            ui,
            Profile::ALL[pick].label(),
            &mut pick,
            Profile::ALL.len(),
        );
    });
    ui.data_mut(|d| d.insert_temp(id, pick));
    if glass(ui, "APPLY: REPLACES ITS BINDINGS") {
        page.apply_profile(&device.identity, Profile::ALL[pick]);
    }
    muted(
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
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        body(ui, "Name");
        let name =
            ui.add(egui::TextEdit::singleline(&mut page.flight.profile_name).desired_width(200.0));
        crate::osk::offer(
            ui.ctx(),
            &name,
            "Profile name",
            &page.flight.profile_name,
            false,
        );
        if glass(ui, "SAVE") {
            let name = page.flight.profile_name.clone();
            page.save_profile(&device.identity, &name);
        }
        if glass(ui, "EXPORT") {
            let name = page.flight.profile_name.clone();
            page.export_profile(&device.identity, &name);
        }
    });
    let saved = page.saved_profiles();
    if !saved.is_empty() {
        let id = egui::Id::new("device-saved-profile");
        let mut index = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0) % saved.len();
        ui.horizontal(|ui| {
            body(ui, "Saved");
            chooser(ui, &saved[index], &mut index, saved.len());
            if glass(ui, "LOAD") {
                page.load_profile(&device.identity, &saved[index]);
            }
        });
        ui.data_mut(|d| d.insert_temp(id, index));
    }
}

pub(super) fn mode_word(binding: &Binding) -> &'static str {
    match (binding.control, binding.mode) {
        (Control::Axis(_), Mode::Rate) => " (rate)",
        (Control::Axis(_), Mode::Absolute) if binding.is_lever() => {
            if binding.shape.reverse_below.is_some() {
                " (lever, reverse zone)"
            } else {
                " (lever)"
            }
        }
        (Control::Axis(_), Mode::Absolute) => " (absolute)",
        (_, Mode::Buttons) if binding.step.is_some() => " (steps)",
        (_, Mode::Buttons) => " (held, moves it)",
        _ => "",
    }
}

/// The binding's output now, -1..1 (a lever's reverse negative), or
/// whether it is held.
pub(super) fn output(page: &Page, index: usize) -> Option<f32> {
    let binding = &page.controls.bindings[index];
    let raw = page.raw_of(index)?;
    Some(match (binding.action, binding.mode) {
        (Action::Axis(AxisTarget::Throttle), Mode::Absolute) => match binding.shape.throttle(raw) {
            (level, true) => -level,
            (level, false) => level,
        },
        _ => binding.shape.centred(raw),
    })
}

pub(super) fn held(page: &Page, binding: &Binding) -> bool {
    let Some(device) = page.selected_device() else {
        return false;
    };
    match binding.control {
        Control::Button(i) => device.buttons.get(i).copied().unwrap_or(false),
        Control::Hat(i, direction) => device.hats.get(i).is_some_and(|h| direction.held_by(*h)),
        Control::Axis(_) => false,
    }
}

/// What a click on a row asks for, carried out after the list is drawn.
enum RowAsk {
    Open(usize),
    Close,
    Rebind(usize),
    Clear(usize),
}

fn bindings_panel(ui: &mut Ui, page: &mut Page) {
    let Some(identity) = page.flight.selected.clone() else {
        muted(ui, "Pick a device on the left.");
        return;
    };
    let indices = page.bindings_of(&identity);
    if indices.is_empty() {
        muted(
            ui,
            "Nothing bound. APPLY a profile, or choose an action and select BIND INPUT.",
        );
    }
    let mut ask = None;
    let mut fold = None;
    // Use the column's viewport. Nesting a second scroll area here let its
    // height collapse to a single row when the device list was scrolled.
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
        ui.horizontal(|ui| {
            label(
                ui,
                &type_ramp::LIST_SUB,
                palette::TEXT_MUTED,
                &format!("{} ({})", group.label(), rows.len()),
            );
            if glass(ui, if folded { "SHOW" } else { "HIDE" }) {
                fold = Some((group, !folded));
            }
        });
        if folded {
            continue;
        }
        for index in &rows {
            let index = *index;
            ui.push_id(("binding", index), |ui| {
                let binding = page.controls.bindings[index].clone();
                ui.horizontal_wrapped(|ui| {
                    data(ui, &binding.control.label());
                    let twice = !page.conflicts_of(index).is_empty();
                    ui.horizontal(|ui| {
                        body(
                            ui,
                            &format!("{}{}", binding.action.label(), mode_word(&binding)),
                        );
                        if twice {
                            label(ui, &type_ramp::LIST_SUB, palette::DANGER, "bound twice");
                        }
                    });
                    match output(page, index) {
                        Some(value) => axis_bar(ui, value, None),
                        None => {
                            let on = held(page, &binding);
                            label(
                                ui,
                                &type_ramp::DATA,
                                if on {
                                    palette::AMBER
                                } else {
                                    palette::TEXT_MUTED
                                },
                                if on { "held" } else { "-" },
                            );
                        }
                    }
                    ui.horizontal(|ui| {
                        let open = page.flight.row == Some(index);
                        if glass(ui, if open { "CLOSE" } else { "SETTINGS" }) {
                            ask = Some(if open {
                                RowAsk::Close
                            } else {
                                RowAsk::Open(index)
                            });
                        }
                        if glass(ui, "REBIND") {
                            ask = Some(RowAsk::Rebind(index));
                        }
                        if glass(ui, "CLEAR") {
                            ask = Some(RowAsk::Clear(index));
                        }
                    });
                });
                if page.flight.row == Some(index) {
                    settings(ui, page, index);
                }
                ui.separator();
            });
        }
    }
    if let Some((group, folded)) = fold {
        page.flight.folded[group.index()] = folded;
    }
    match ask {
        Some(RowAsk::Open(index)) => page.flight.row = Some(index),
        Some(RowAsk::Close) => page.flight.row = None,
        Some(RowAsk::Rebind(index)) => page.rebind_by_moving(index),
        Some(RowAsk::Clear(index)) => page.clear_binding(index),
        None => {}
    }
    ui.add_space(8.0);
    muted(
        ui,
        "A hat bound to nothing glances (Classic) or looks about (Enhanced) as the preset does; bind its four directions to anything, glances among them.",
    );
}

/// **What waits for the player**: a control to move, a question, a range.
fn waiting(ui: &mut Ui, page: &mut Page) {
    let status = page.status.clone().unwrap_or_default();
    if page.flight.capture.is_some() {
        reading(ui, &status);
        if glass(ui, "CANCEL") {
            page.cancel_wait();
        }
    } else if page.flight.conflict.is_some() {
        reading(ui, &status);
        ui.horizontal(|ui| {
            if glass(ui, "REPLACE") {
                page.answer(Answer::Replace);
            }
            if glass(ui, "KEEP BOTH") {
                page.answer(Answer::Both);
            }
            if glass(ui, "CANCEL") {
                page.answer(Answer::Cancel);
            }
        });
    } else if let Some(learning) = page.flight.learning {
        reading(ui, &status);
        ui.horizontal(|ui| {
            axis_bar(ui, page.raw_of(learning.index).unwrap_or(0.0), None);
            data(
                ui,
                &format!("seen {:+.3} to {:+.3}", learning.low, learning.high),
            );
        });
        ui.horizontal(|ui| {
            if glass(ui, "DONE") {
                page.finish_learning();
            }
            if glass(ui, "SKIP") {
                page.skip_learning();
            }
        });
    } else if !status.is_empty() {
        // **The line takes one of the panel's ids whether it is said or
        // not**, so the bindings' controls under it keep theirs as it comes
        // and goes: a pad's ring on a setting's value stays there as its
        // first step says "Changed." (egui numbers a control by the controls
        // before it).
        ui.scope(|ui| muted(ui, &status));
    } else {
        ui.skip_ahead_auto_ids(1);
    }
    ui.add_space(6.0);
}

/// **One binding's settings**: its mode, and for an axis invert, the dead
/// zone, saturation, curve, its range, a lever's reverse zone and a held
/// axis's threshold. Saved when a drag ends, or at once for a click.
fn settings(ui: &mut Ui, page: &mut Page, index: usize) {
    let mut binding = page.controls.bindings[index].clone();
    let before = binding.clone();
    let mut save = false;
    panel_title(
        ui,
        &format!("{}: {}", binding.control.label(), binding.action.label()),
    );
    ui.add_space(6.0);
    if matches!(binding.control, Control::Axis(_)) {
        if let Action::Axis(target) = binding.action {
            ui.horizontal(|ui| {
                save |= ui
                    .radio_value(&mut binding.mode, Mode::Rate, "Rate: deflection moves it")
                    .changed();
                if target != AxisTarget::LegsTurn {
                    save |= ui
                        .radio_value(
                            &mut binding.mode,
                            Mode::Absolute,
                            "Absolute: position sets it",
                        )
                        .changed();
                }
            });
        }
        save |= ui.checkbox(&mut binding.shape.invert, "Invert").changed();
        let lever = binding.is_lever();
        let mut slider =
            |ui: &mut Ui, text: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>| {
                body(ui, text);
                // Three decimals shown, not stored: egui's `max_decimals`
                // rounds the value itself on every draw and calls that a
                // change, so opening a Classic lever's settings rewrote its
                // 120/1202 stop as 0.1 and saved it.
                // **The pad's Left and Right step a ringed value** by a
                // hundredth of its range (`ui::pad_slider`).
                let step = crate::ui::slider_step(&range);
                let mut response = ui.add(
                    egui::Slider::new(&mut *value, range.clone())
                        .custom_formatter(|v, _| format!("{v:.3}")),
                );
                crate::ui::pad_slider(&mut response, value, range, step);
                save |= response.drag_stopped() || (response.changed() && !response.dragged());
                ui.end_row();
            };
        egui::Grid::new("device-axis-settings")
            .num_columns(2)
            .show(ui, |ui| {
                slider(
                    ui,
                    if lever {
                        "Dead zone at idle"
                    } else {
                        "Dead zone about the centre"
                    },
                    &mut binding.shape.dead_zone,
                    DEAD_ZONE,
                );
                slider(
                    ui,
                    "Saturation (the end reached at)",
                    &mut binding.shape.saturation,
                    SATURATION,
                );
                slider(ui, "Curve (1 straight)", &mut binding.shape.curve, CURVE);
                if lever && let Some(zone) = &mut binding.shape.reverse_below {
                    slider(
                        ui,
                        "Reverse zone (of the lever's travel)",
                        zone,
                        REVERSE_ZONE,
                    );
                }
                if matches!(binding.mode, Mode::Held | Mode::OneShot) {
                    slider(ui, "Held past", &mut binding.threshold, 0.05..=0.95);
                }
            });
        if lever {
            let mut zone = binding.shape.reverse_below.is_some();
            if ui
                .checkbox(&mut zone, "Reverse zone at the bottom of the lever")
                .changed()
            {
                binding.shape.reverse_below = zone.then_some(0.15);
                save = true;
            }
        }
        ui.horizontal(|ui| {
            match binding.shape.range {
                Some([low, high]) => data(ui, &format!("Range learned: {low:+.3} to {high:+.3}")),
                None => data(ui, "Range: the device's full travel"),
            }
            if glass(ui, "LEARN RANGE") {
                page.start_learning(index);
            }
            if binding.shape.range.is_some() && glass(ui, "FULL RANGE") {
                binding.shape.range = None;
                save = true;
            }
        });
    } else {
        muted(
            ui,
            "A button or a hat's direction: held or pressed, no shaping.",
        );
        if binding.mode == Mode::Buttons {
            ui.horizontal(|ui| {
                save |= ui
                    .radio_value(&mut binding.direction, 1.0, "Moves it up or right")
                    .changed();
                save |= ui
                    .radio_value(&mut binding.direction, -1.0, "Moves it down or left")
                    .changed();
            });
        }
    }
    keep_settings(page, index, &before, binding, save);
}

/// **A binding's settings as the page left them** (the desktop's and the
/// touch page's): an axis's saturation kept past its dead zone; the binding
/// kept only if its row is still the one the page opened (a rebind or a
/// clear in the same pass moved the list); saved when a control asked.
pub(super) fn keep_settings(
    page: &mut Page,
    index: usize,
    before: &Binding,
    mut binding: Binding,
    save: bool,
) {
    if matches!(binding.control, Control::Axis(_))
        && binding.shape.saturation <= binding.shape.dead_zone
    {
        binding.shape.saturation = (binding.shape.dead_zone + 0.05).min(1.0);
    }
    if binding != *before && page.controls.bindings.get(index) == Some(before) {
        page.controls.bindings[index] = binding;
    }
    if save {
        page.save_change();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{DeviceKind, Hat};

    #[test]
    fn hotas_panes_keep_independent_scroll_positions() {
        use egui::{Event, Modifiers, MouseWheelUnit};
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(600.);
        let device = DeviceSnapshot {
            identity: "review-stick".into(),
            name: "Flight stick".into(),
            kind: DeviceKind::Unknown,
            vendor: None,
            product: None,
            axes: vec![0.; 8],
            buttons: vec![false; 64],
            hats: vec![Hat::Centre; 2],
        };
        let mut page = Page::default();
        page.flight.selected = Some(device.identity.clone());
        page.controls.bindings = Profile::ClassicSideWinder.bindings(&device);
        page.flight.devices.push(device);
        let before = page.controls.bindings.clone();
        for (i, x) in [100., 740., 100., 740., 100.].into_iter().enumerate() {
            for _ in 0..3 {
                host.push_event(Event::PointerMoved(egui::pos2(x, 140.)));
                host.push_event(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: egui::vec2(0., -64.),
                    modifiers: Modifiers::NONE,
                });
                let (paint, _) = host.run((960, 600), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| flight_devices(ui, &mut page));
                });
                if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                    let mut buffer = mercs_render::raster::Framebuffer::new(960, 600);
                    paint.paint(&mut buffer);
                    let png = mercs_render::png::encode_rgba(960, 600, &buffer.colour);
                    std::fs::write(
                        std::path::PathBuf::from(dir).join(format!("hotas-{i}.png")),
                        png,
                    )
                    .unwrap();
                }
            }
        }
        assert_eq!(page.controls.bindings, before);
    }

    #[test]
    fn scroll_height_is_independent_of_parent_space_and_content() {
        let ctx = egui::Context::default();
        crate::ui::install_theme(&ctx);
        for (space, rows) in [(600., 48), (32., 48), (80., 1), (600., 48)] {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_max_height(space);
                    let rect = device_scroll(ui, "bindings", 300., |ui| {
                        for i in 0..rows {
                            ui.label(format!("Control {i}"));
                        }
                    });
                    assert!((rect.height() - 300.).abs() < 1., "{rect:?}");
                });
            });
        }
    }

    /// **Opening a binding's settings changes nothing**: a Classic lever's
    /// 120/1202 stop is kept to the last digit and nothing is saved until a
    /// control is touched (egui's `max_decimals` rounded it to 0.1 on sight
    /// and saved it, the vJoy page run of 2026-11-08).
    #[test]
    fn opening_a_levers_settings_changes_nothing() {
        let device = DeviceSnapshot {
            identity: "a".to_owned(),
            name: "vJoy Device".to_owned(),
            kind: DeviceKind::Unknown,
            vendor: None,
            product: None,
            axes: vec![0.0; 4],
            buttons: vec![false; 12],
            hats: vec![Hat::Centre],
        };
        let mut page = Page::default();
        page.controls.bindings = Profile::ClassicSideWinder.bindings(&device);
        let lever = page
            .controls
            .bindings
            .iter()
            .position(Binding::is_lever)
            .expect("the SideWinder profile has a lever");
        let before = page.controls.bindings.clone();
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        for _ in 0..3 {
            let _ = context.run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| settings(ui, &mut page, lever));
            });
        }
        assert_eq!(page.controls.bindings, before);
        assert_eq!(page.status, None, "nothing saved");
    }
}
