// **Two identical sticks** (ADR 0110, the owner's rule of 2026-11-07): where
// two connected flight devices would have one identity (macOS, or any
// platform where SDL gives no path), this question sits over the shell's
// main menu, which it holds until the player pulls the trigger on the left
// stick (`crate::devices::live`, which reads the answer from the sticks
// themselves) or skips it. `MERCS_DEVICES_TWIN_PROMPT=force` shows it on
// Windows, with this PC's vJoy 3 and 4 as the pair.

use super::menu_pages::{Kind, action};
use super::title_screen::{ink, tracked};
use super::*;

/// The question over the main menu, while the devices ask it.
pub(super) fn twin_question(context: &egui::Context) {
    let Some(question) = crate::devices::live::twin_question() else {
        return;
    };
    let screen = context.screen_rect();
    egui::Area::new(egui::Id::new("twin-question-dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(context, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(170));
        });
    let heading = if question.count == 2 {
        "TWO IDENTICAL STICKS".to_owned()
    } else {
        format!("{} IDENTICAL STICKS", question.count)
    };
    let detail = format!(
        "{} {:?} are connected, and nothing tells them apart. Pull the trigger on \
         the LEFT stick.",
        if question.count == 2 {
            "Two".to_owned()
        } else {
            question.count.to_string()
        },
        question.name
    );
    let after = if question.count == 2 {
        "The other is the right stick for this session. The game asks again when it starts next."
    } else {
        "The others are numbered as they were found, for this session. The game asks again when \
         it starts next."
    };
    egui::Area::new(egui::Id::new("twin-question"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(context, |ui| {
            let width = 600.0;
            ui.set_width(width);
            let top = ui.cursor().min;
            let glass = ui.painter().add(egui::Shape::Noop);
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.set_width(width - 56.0);
                    let heading = tracked(ui.painter(), &heading, 26.0, 0.04, true);
                    let (at, _) = ui.allocate_exact_size(heading.size(), egui::Sense::hover());
                    ui.painter()
                        .galley(at.min, heading, colour(palette::TEXT_TITLE));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(&detail)
                            .font(ui::font_id(&type_ramp::BODY))
                            .color(colour(palette::TEXT_BODY)),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(after)
                            .font(ui::font_id(&type_ramp::LIST_SUB))
                            .color(colour(palette::TEXT_MUTED)),
                    );
                    ui.add_space(20.0);
                    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    if action(ui, "SKIP", Kind::Secondary) || escape {
                        crate::devices::live::skip_twin_question();
                    }
                });
            });
            ui.add_space(24.0);
            let rect = egui::Rect::from_min_size(top, egui::vec2(width, ui.min_rect().height()));
            ui.painter().set(
                glass,
                egui::Shape::Vec(vec![
                    egui::Shape::rect_filled(rect, 0.0, colour(palette::FIELD_BLACK)),
                    egui::Shape::rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0, ink(palette::AMBER, 0.6)),
                        egui::StrokeKind::Inside,
                    ),
                    egui::Shape::rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height())),
                        0.0,
                        colour(palette::AMBER),
                    ),
                ]),
            );
        });
}
