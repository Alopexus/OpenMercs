// **The Options page's tabs**: their names and order, that they stand in one
// line on the desktop's two pages and on the touch frame, and that every
// sound row is on SOUND and nowhere else.

use super::*;
use crate::ui::touch::kit;

const NAMES: [&str; 6] = [
    "GAMEPLAY",
    "PRESENTATION",
    "GRAPHICS",
    "SOUND",
    "CONTROLS",
    "ABOUT",
];

/// The page's inner width: beside the title, from the Bridge (both in the
/// 1080-high frame every desktop size draws in), and two narrower windows.
const WIDTHS: [f32; 4] = [848.0, 904.0, 680.0, 520.0];

/// What the volumes, the music and the sounds are headed (in capitals) and
/// labelled.
const SOUND_ROWS: [&str; 14] = [
    "VOLUME",
    "Master volume",
    "Effects",
    "Speech",
    "Music",
    "Interface",
    "MUSIC",
    "Remade soundtrack",
    "Loop music without gaps",
    "Music in the menus",
    "ORIGINAL SOUNDTRACK FOLDER",
    "WEAPON AND MECH SOUNDS",
    "Enhanced sound effects",
    "Remade sounds by Kh0rnz. Missing sounds use originals. Applies next flight.",
];

/// Every text the pass has laid down, and where.
fn texts(context: &egui::Context) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => out.push((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
    if !layers.contains(&egui::LayerId::background()) {
        layers.push(egui::LayerId::background());
    }
    let mut out = Vec::new();
    context.graphics(|graphics| {
        for layer in layers {
            if let Some(list) = graphics.get(layer) {
                for clipped in list.all_entries() {
                    walk(&clipped.shape, &mut out);
                }
            }
        }
    });
    out
}

fn shell(tag: &str) -> Shell {
    Shell::new(mercs_shell::saves::SaveStore::new(
        std::env::temp_dir().join(format!("options-tabs-{tag}-{}", std::process::id())),
    ))
}

fn view(shell: &Shell) -> mercs_shell::shell::OptionsView {
    mercs_shell::shell::OptionsView {
        ruleset: shell.ruleset,
        rules_preset: shell.ruleset.rules.preset(),
        presentation_preset: shell.ruleset.presentation.preset(),
    }
}

/// The desktop's page on a tall window, `width` across, the named tab open.
fn desktop(shell: &mut Shell, tab: &str, width: f32) -> Vec<(String, egui::Rect)> {
    if let Some((tab, _)) = TAB_NAMES.iter().find(|(_, name)| *name == tab) {
        choose_tab(*tab);
    }
    let context = egui::Context::default();
    crate::ui::install_theme(&context);
    let mut out = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 4000.0),
            )),
            ..egui::RawInput::default()
        };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(context, |ui| {
                    let view = view(shell);
                    options(ui, shell, &view, Part::Body, &None);
                });
            out = texts(context);
        });
    }
    reset_tab();
    out
}

/// Where each tab's name stands, in the strip's order: the names on the
/// first one's line (a section can be headed as a tab is named).
fn strip(drawn: &[(String, egui::Rect)]) -> Vec<(&str, egui::Rect)> {
    let first = drawn.iter().find(|(text, _)| text == NAMES[0]).unwrap().1;
    drawn
        .iter()
        .filter(|(text, rect)| {
            NAMES.contains(&text.as_str()) && rect.y_range().contains(first.center().y)
        })
        .map(|(text, rect)| (text.as_str(), *rect))
        .collect()
}

#[test]
fn the_tabs_stand_in_one_line_on_every_page_that_has_them() {
    let mut shell = shell("line");
    for width in WIDTHS {
        let drawn = desktop(&mut shell, "GAMEPLAY", width);
        let strip = strip(&drawn);
        assert_eq!(strip.iter().map(|s| s.0).collect::<Vec<_>>(), NAMES);
        for pair in strip.windows(2) {
            assert!(
                pair[1].1.left() - pair[0].1.right() >= 8.0,
                "{width}: {pair:?}"
            );
        }
        let last = strip.last().unwrap().1;
        assert!(last.right() <= width, "{width}: the strip ends at {last:?}");
    }
}

#[test]
fn the_touch_pages_tabs_stop_short_of_its_name() {
    let mut shell = shell("touch");
    choose_tab(Tab::Gameplay);
    for (size, density) in kit::DISPLAYS {
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(size, |context| {
                let view = view(&shell);
                super::super::shell_touch::options(context, &mut shell, &view);
                drawn = texts(context);
            });
        }
        let strip = strip(&drawn);
        assert_eq!(strip.iter().map(|s| s.0).collect::<Vec<_>>(), NAMES);
        for pair in strip.windows(2) {
            assert!(
                pair[1].1.left() - pair[0].1.right() >= 8.0,
                "{size:?}: {pair:?}"
            );
        }
        let title = drawn.iter().find(|(t, _)| t == "OPTIONS").unwrap().1;
        assert!(
            title.left() - strip.last().unwrap().1.right() >= 16.0,
            "{size:?}: {strip:?} against {title:?}"
        );
    }
    reset_tab();
}

/// **Every sound row is on SOUND, in its order, and on no other tab.**
#[test]
fn the_sound_rows_are_on_the_sound_tab_alone() {
    let mut shell = shell("rows");
    let drawn = desktop(&mut shell, "SOUND", 904.0);
    let mut from = 0;
    for row in SOUND_ROWS {
        let at = drawn[from..].iter().position(|(text, _)| text == row);
        assert!(
            at.is_some(),
            "SOUND has {row:?} after {from}: {:?}",
            drawn.iter().map(|d| &d.0).collect::<Vec<_>>()
        );
        from += at.unwrap();
    }
    for level in crate::sound_settings::Level::ALL {
        let rows = drawn.iter().filter(|(t, _)| t == level.name()).count();
        assert_eq!(rows, 1, "{}", level.name());
    }
    for tab in ["PRESENTATION", "GAMEPLAY", "GRAPHICS"] {
        let drawn = desktop(&mut shell, tab, 904.0);
        for row in SOUND_ROWS {
            assert!(
                drawn.iter().all(|(text, _)| text != row),
                "{tab} has {row:?}"
            );
        }
    }
    let presentation = desktop(&mut shell, "PRESENTATION", 904.0);
    assert!(presentation.iter().any(|(t, _)| t == "MOTION RIG"));
}

/// **The number's row that SOUND and every page of GRAPHICS share**: Enter
/// (the pad's A) on one away from its default asks for the default, on one
/// that stands there for nothing; and the row is the one stop, its DEFAULT
/// key the pointer's alone.
#[test]
fn a_numbers_row_returns_to_its_default_on_enter() {
    let context = egui::Context::default();
    crate::ui::install_theme(&context);
    let frame = |value: f32, key: Option<egui::Key>| {
        let mut asked = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 300.0),
            )),
            events: key
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .into_iter()
                .collect(),
            ..egui::RawInput::default()
        };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                asked = stepper_with(
                    ui,
                    "Field of view",
                    value,
                    60.0..=120.0,
                    1.0,
                    "100",
                    Some(90.0),
                    None,
                    SETTING_HEIGHT,
                );
            });
        });
        asked
    };
    frame(100.0, None);
    frame(100.0, Some(egui::Key::Tab));
    frame(100.0, None);
    let row = context.memory(egui::Memory::focused);
    assert!(row.is_some());
    assert_eq!(frame(100.0, Some(egui::Key::Enter)), Some(90.0));
    assert_eq!(frame(90.0, Some(egui::Key::Enter)), None);
    frame(100.0, None);
    let stops = context.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        widgets
            .layers()
            .flat_map(|(_, layer)| layer.iter())
            .filter(|w| w.enabled && w.sense.is_focusable())
            .count()
    });
    assert_eq!(stops, 1, "the DEFAULT key is no stop");
}
