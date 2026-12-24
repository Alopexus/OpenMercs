// **The first-run setup's window, drawn** (ADR 0194): the menu pages' look
// (`menu_pages`) over the setup's state (`crate::install_window::Setup`).
//
// One page: what OpenMercs needs and why, a field for the game's folder,
// BROWSE (the system's own folder dialog), CHECK, CONTINUE and QUIT under it, then either what the check found (the
// archive and each loose file, found or missing with what is lost without
// it) or, before any check, where the search looked. CONTINUE is lit once
// the archive is usable.

use super::menu_pages::{Kind, action, field, note, paint_glass, section};
use super::title_screen::{gradient, ink, tracked};
use super::*;

use crate::install::{Item, State};
use crate::install_window::Setup;

/// The page's outer margin.
const MARGIN: f32 = 32.0;
/// A found or missing file's row.
const ITEM_HEIGHT: f32 = 46.0;
/// Where a row's second column starts, right of the file's name.
const ITEM_COLUMN: f32 = 190.0;

/// **The window, one frame.**
pub(super) fn draw(context: &egui::Context, setup: &mut Setup) {
    let frame = egui::Frame::new()
        .fill(colour(palette::FIELD_BLACK))
        .inner_margin(egui::Margin::same(MARGIN as i8));
    egui::CentralPanel::default()
        .frame(frame)
        .show(context, |ui| {
            let screen = ui.ctx().screen_rect();
            gradient(
                ui.painter(),
                egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), 200.0)),
                ink(palette::AMBER, 0.07),
                egui::Color32::TRANSPARENT,
            );
            let title = tracked(ui.painter(), "OPENMERCS NEEDS THE ORIGINAL GAME", 30.0, 0.08, true);
            let (at, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), title.size().y),
                egui::Sense::hover(),
            );
            ui.painter()
                .galley(at.min, title, colour(palette::TEXT_TITLE));
            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "OpenMercs plays MechWarrior 2: Mercenaries from your own copy of the game and ships none of its files. Tell it the folder that holds MW2.PRJ. It reads the game where it is and writes nothing there. You have a CD or a disc image? Do not install it: start the OpenMercs launcher, which reads both.",
                )
                .font(ui::font_id(&type_ramp::BODY))
                .color(colour(palette::TEXT_BODY)),
            );
            ui.add_space(18.0);
            let typed = field(
                ui,
                "The game's folder",
                &mut setup.field,
                "Paste its path, BROWSE for it, or drop the folder here",
            );
            if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                setup.check();
            }
            ui.add_space(10.0);
            // The four keys together under the field, so none of them
            // leaves the window however long the list under them grows.
            let ready = setup.can_continue();
            let (mut browse, mut check, mut go, mut quit) = (false, false, false, false);
            ui.horizontal(|ui| {
                browse = ui
                    .add_enabled_ui(!setup.browsing, |ui| action(ui, "BROWSE", Kind::Secondary))
                    .inner;
                ui.add_space(10.0);
                check = action(ui, "CHECK", Kind::Secondary);
                ui.add_space(10.0);
                go = ui
                    .add_enabled_ui(ready, |ui| action(ui, "CONTINUE", Kind::Primary))
                    .inner;
                ui.add_space(10.0);
                quit = action(ui, "QUIT", Kind::Secondary);
            });
            if browse {
                setup.browse();
            }
            if check {
                setup.check();
            }
            if go {
                setup.take_continue(crate::install::remember);
            }
            if quit {
                setup.quit();
            }
            ui.add_space(8.0);
            note(
                ui,
                if setup.browsing {
                    "Choose the game's folder in the window that opened: the folder that holds MW2.PRJ."
                } else if ready {
                    "CONTINUE starts the game and remembers this folder. What is missing costs what its line says and stops nothing."
                } else {
                    "CONTINUE lights once MW2.PRJ is found and reads as the game's archive."
                },
            );
            if let Some(trouble) = &setup.trouble {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(trouble)
                        .font(ui::font_id(&type_ramp::BODY))
                        .color(colour(palette::AMBER_BRIGHT)),
                );
            }
            ui.add_space(14.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match &setup.report {
                    Some(report) => {
                        section(ui, "What is there");
                        note(ui, &report.archive.display().to_string());
                        ui.add_space(6.0);
                        for item in &report.items {
                            item_row(ui, item);
                        }
                    }
                    None if !setup.looked.is_empty() => {
                        section(ui, "Looked for it here, and did not find it");
                        for folder in &setup.looked {
                            note(ui, &folder.display().to_string());
                        }
                    }
                    None => {}
                });
        });
}

/// One thing the game reads: its name, what it holds, and what the check
/// found, coloured by whether that stops the game, costs something or is
/// well.
fn item_row(ui: &mut Ui, item: &Item) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ITEM_HEIGHT),
        egui::Sense::hover(),
    );
    let tone = match (&item.state, item.needed()) {
        (State::Tested | State::Found | State::QuadrilogyCatalogue, _) => palette::MONEY_POS,
        (State::Preview(_) | State::Untested, _) | (State::Missing, false) => palette::AMBER_BRIGHT,
        (State::Missing | State::Unreadable(_), _) => palette::MONEY_NEG,
    };
    paint_glass(ui.painter(), rect, 0.0, tone);
    let painter = ui.painter();
    let name = tracked(painter, item.name, 16.0, 0.08, true);
    painter.galley(
        egui::pos2(rect.left() + 18.0, rect.center().y - name.size().y * 0.5),
        name,
        colour(palette::TEXT_TITLE),
    );
    let what = painter.layout_no_wrap(
        item.what.to_owned(),
        ui::font_id(&type_ramp::BODY_SMALL),
        colour(palette::TEXT_BODY),
    );
    painter.galley(
        egui::pos2(rect.left() + ITEM_COLUMN, rect.top() + 6.0),
        what,
        colour(palette::TEXT_BODY),
    );
    let words = painter.layout_no_wrap(
        item.words(),
        ui::font_id(&type_ramp::LIST_SUB),
        colour(tone),
    );
    painter.galley(
        egui::pos2(
            rect.left() + ITEM_COLUMN,
            rect.bottom() - words.size().y - 7.0,
        ),
        words,
        colour(tone),
    );
    ui.add_space(4.0);
}
