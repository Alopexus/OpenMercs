//! **The first-connect prompt drawn** (ADR 0110, phase 5's second part;
//! the logic is `devices::prompt`): over the title's main menu, as the twin
//! question is, and over the mission menu, a glass panel with a row per
//! device arriving: its name and what it has, and the profile it is to
//! take, stepped by `<` and `>`; APPLY and NOT NOW beneath. Drawn with the
//! shell's token sheet alone (as the mission menu is), so the shell and the
//! flight draw it the same.

use crate::devices::prompt::{Click, Question};
use crate::pad_bindings::MenuNav;
use mercs_shell::theme::{self, palette, type_ramp};

/// What the player did on the prompt this pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Click(Click),
    /// A key, as the pad's step (the shell's keyboard; the flight's keys go
    /// through the mission menu's own).
    Step(MenuNav),
}

fn colour(c: theme::Colour) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

const WIDTH: f32 = 760.0;
const ACCENT: f32 = 4.0;
const ROW: f32 = 58.0;
const BUTTON: egui::Vec2 = egui::vec2(150.0, 40.0);
const STEPPER: f32 = 34.0;

/// What a device is, by what it has (or its side, for a twin).
fn what(device: &crate::devices::DeviceSnapshot) -> String {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let counts = format!(
        "{}, {}, {}",
        plural(device.axes.len(), "axis", "axes"),
        plural(device.buttons.len(), "button", "buttons"),
        plural(device.hats.len(), "hat", "hats")
    );
    if device.identity.ends_with("#left") {
        format!("the left stick; {counts}")
    } else if device.identity.ends_with("#right") {
        format!("the right stick; {counts}")
    } else {
        counts
    }
}

/// **Paint the question**, over a dimmed frame, and say what the pointer
/// (and, with `keys`, the keyboard) did.
pub fn draw(context: &egui::Context, question: &Question, keys: bool) -> Option<Taken> {
    let mut taken = None;
    let screen = context.screen_rect();
    egui::Area::new(egui::Id::new("first-connect"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(context, |ui| {
            // The whole frame takes the pointer, so nothing behind is clicked.
            let (_, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            let painter = ui.painter().clone();
            painter.rect_filled(screen, 0.0, colour(palette::FIELD_BLACK.with_alpha(170)));
            let pad = theme::frame::PANEL_PADDING;
            let gap = theme::frame::GUTTER;
            let width = WIDTH.min(screen.width() - 32.0);
            let inner = width - 2.0 * pad;
            let several = question.devices.len() > 1;
            let title = painter.layout_no_wrap(
                if several {
                    format!("{} NEW FLIGHT DEVICES", question.devices.len())
                } else {
                    "A NEW FLIGHT DEVICE".to_owned()
                },
                crate::ui::font_id(&type_ramp::PANEL_TITLE),
                colour(palette::TEXT_TITLE),
            );
            let first = if question.classic {
                "Under Classic's look the original's choice comes first"
            } else if several {
                "Enhanced's choice for the devices together comes first"
            } else {
                "Enhanced's choice comes first"
            };
            let body = painter.layout(
                if several {
                    format!(
                        "Which setup is this? {first}. APPLY gives each device the profile \
                         shown; NONE leaves one unbound. The Controls page changes them later."
                    )
                } else {
                    format!(
                        "Which setup is it? {first}. APPLY gives it the profile shown; NONE \
                         leaves it unbound. The Controls page changes it later."
                    )
                },
                crate::ui::font_id(&type_ramp::BODY),
                colour(palette::TEXT_BODY),
                inner,
            );
            let hint = painter.layout(
                if several {
                    "HAT UP AND DOWN: THE DEVICE   LEFT AND RIGHT: ITS PROFILE   TRIGGER: APPLY   \
                     THUMB BUTTON: NOT NOW   (THE PAD'S D-PAD, A AND B; THE ARROWS, ENTER AND ESC)"
                } else {
                    "HAT: THE PROFILE   TRIGGER: APPLY   THUMB BUTTON: NOT NOW   (THE PAD'S \
                     D-PAD, A AND B; THE ARROWS, ENTER AND ESC)"
                }
                .to_owned(),
                crate::ui::font_id(&type_ramp::FOOTNOTE),
                colour(palette::TEXT_MUTED),
                inner,
            );
            let rows = question.devices.len() as f32;
            let height = ACCENT
                + pad
                + title.size().y
                + gap
                + body.size().y
                + pad
                + rows * (ROW + gap)
                + pad * 0.5
                + BUTTON.y
                + pad * 0.5
                + hint.size().y
                + pad;
            let panel = egui::Rect::from_center_size(screen.center(), egui::vec2(width, height));
            painter.rect_filled(panel, 0.0, colour(palette::PANEL_READ));
            painter.rect_filled(panel, 0.0, colour(palette::FIELD_BLACK.with_alpha(200)));
            painter.rect_stroke(
                panel,
                0.0,
                egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)),
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(panel.min, egui::vec2(width, ACCENT)),
                0.0,
                colour(palette::AMBER),
            );
            let left = panel.min.x + pad;
            let right = panel.max.x - pad;
            let mut y = panel.min.y + ACCENT + pad;
            painter.galley(
                egui::pos2(left, y),
                title.clone(),
                colour(palette::TEXT_TITLE),
            );
            y += title.size().y + gap;
            painter.galley(
                egui::pos2(left, y),
                body.clone(),
                colour(palette::TEXT_BODY),
            );
            y += body.size().y + pad;
            for (i, device) in question.devices.iter().enumerate() {
                let focused = i == question.row;
                let rect =
                    egui::Rect::from_min_max(egui::pos2(left, y), egui::pos2(right, y + ROW));
                painter.rect_filled(
                    rect,
                    0.0,
                    colour(if focused {
                        palette::AMBER.with_alpha(28)
                    } else {
                        palette::FIELD_BLACK.with_alpha(120)
                    }),
                );
                if focused {
                    painter.rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(4.0, ROW)),
                        0.0,
                        colour(palette::AMBER),
                    );
                }
                let text_left = rect.min.x + 14.0;
                painter.text(
                    egui::pos2(text_left, rect.min.y + 8.0),
                    egui::Align2::LEFT_TOP,
                    &device.name,
                    crate::ui::font_id(&type_ramp::LIST_TITLE),
                    colour(palette::TEXT_TITLE),
                );
                painter.text(
                    egui::pos2(text_left, rect.max.y - 8.0),
                    egui::Align2::LEFT_BOTTOM,
                    what(device),
                    crate::ui::font_id(&type_ramp::LIST_SUB),
                    colour(palette::TEXT_MUTED),
                );
                // The profile, between its steppers, on the row's right half.
                let chooser = egui::Rect::from_min_max(
                    egui::pos2(rect.center().x - 20.0, rect.min.y + 6.0),
                    egui::pos2(rect.max.x - 8.0, rect.max.y - 6.0),
                );
                let back =
                    egui::Rect::from_min_size(chooser.min, egui::vec2(STEPPER, chooser.height()));
                let on = egui::Rect::from_min_size(
                    egui::pos2(chooser.max.x - STEPPER, chooser.min.y),
                    egui::vec2(STEPPER, chooser.height()),
                );
                for (at, label, by) in [(back, "<", -1), (on, ">", 1)] {
                    let response = ui.interact(
                        at,
                        egui::Id::new(("first-connect-step", i, by)),
                        egui::Sense::click(),
                    );
                    painter.rect_stroke(
                        at,
                        0.0,
                        egui::Stroke::new(
                            1.0,
                            colour(if response.hovered() {
                                palette::AMBER
                            } else {
                                palette::STROKE_GLASS
                            }),
                        ),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        at.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        crate::ui::font_id(&type_ramp::BUTTON),
                        colour(palette::TEXT_BODY),
                    );
                    if response.clicked() {
                        taken = Some(Taken::Click(Click::Turn(i, by)));
                    }
                }
                let middle = (back.max.x + on.min.x) / 2.0;
                let chosen = question.chosen(i).map_or("NONE", |p| p.label());
                painter.text(
                    egui::pos2(middle, chooser.min.y + 2.0),
                    egui::Align2::CENTER_TOP,
                    chosen.to_uppercase(),
                    crate::ui::font_id(&type_ramp::BUTTON_SMALL),
                    colour(if focused {
                        palette::AMBER_BRIGHT
                    } else {
                        palette::TEXT_BODY
                    }),
                );
                painter.text(
                    egui::pos2(middle, chooser.max.y - 2.0),
                    egui::Align2::CENTER_BOTTOM,
                    question.note(i),
                    crate::ui::font_id(&type_ramp::LIST_SUB),
                    colour(palette::TEXT_MUTED),
                );
                y += ROW + gap;
            }
            y += pad * 0.5 - gap;
            let apply = egui::Rect::from_min_size(egui::pos2(left, y), BUTTON);
            let not_now =
                egui::Rect::from_min_size(egui::pos2(left + BUTTON.x + 2.0 * gap, y), BUTTON);
            for (at, label, primary, click) in [
                (apply, "APPLY", true, Click::Apply),
                (not_now, "NOT NOW", false, Click::NotNow),
            ] {
                let response = ui.interact(
                    at,
                    egui::Id::new(("first-connect", label)),
                    egui::Sense::click(),
                );
                if primary {
                    painter.rect_filled(
                        at,
                        0.0,
                        colour(if response.hovered() {
                            palette::AMBER_BRIGHT
                        } else {
                            palette::AMBER
                        }),
                    );
                } else {
                    painter.rect_stroke(
                        at,
                        0.0,
                        egui::Stroke::new(
                            1.0,
                            colour(if response.hovered() {
                                palette::AMBER
                            } else {
                                palette::STROKE_GLASS
                            }),
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
                painter.text(
                    at.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    crate::ui::font_id(&type_ramp::BUTTON),
                    colour(if primary {
                        palette::FIELD_BLACK
                    } else {
                        palette::TEXT_BODY
                    }),
                );
                if response.clicked() {
                    taken = Some(Taken::Click(click));
                }
            }
            y += BUTTON.y + pad * 0.5;
            painter.galley(egui::pos2(left, y), hint, colour(palette::TEXT_MUTED));
        });
    if keys && taken.is_none() {
        taken = context.input_mut(|input| {
            [
                (egui::Key::ArrowUp, MenuNav::Up),
                (egui::Key::ArrowDown, MenuNav::Down),
                (egui::Key::ArrowLeft, MenuNav::Left),
                (egui::Key::ArrowRight, MenuNav::Right),
                (egui::Key::Enter, MenuNav::Accept),
                (egui::Key::Escape, MenuNav::Back),
            ]
            .into_iter()
            .find(|(key, _)| input.consume_key(egui::Modifiers::NONE, *key))
            .map(|(_, step)| Taken::Step(step))
        });
    }
    taken
}
