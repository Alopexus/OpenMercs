//! Settings stay backed by the client's row descriptions and validation.
use super::setup::{reading, secondary, section};
use super::*;
use crate::machine::Row;

const QUICK: [&str; 5] = [
    "Window",
    "Resolution",
    "Quality",
    "VerticalSync",
    "FrameCap",
];
const TABS: [&str; 6] = ["DISPLAY", "QUALITY", "COCKPIT", "HUD", "VR", "ADVANCED"];

fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 0, Color::from_white_alpha(20));
}

pub(super) fn row(
    ui: &mut Ui,
    title: &str,
    height: f32,
    control: impl FnOnce(&mut Ui),
) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        divider(ui);
        ui.horizontal(|ui| {
            ui.set_min_height(height);
            ui.label(title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
        });
    })
    .response
}

fn segments<S: AsRef<str>>(ui: &mut Ui, names: &[S], at: Option<usize>) -> Option<usize> {
    let galleys: Vec<_> = names
        .iter()
        .map(|label| {
            egui::WidgetText::from(caption(&label.as_ref().to_uppercase(), 14., 0.08)).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Button,
            )
        })
        .collect();
    let width = 6. + galleys.iter().map(|item| item.size().x + 28.).sum::<f32>();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 36.), egui::Sense::click());
    entry_focus(&response);
    let painter = ui.painter();
    painter.rect_stroke(
        rect,
        4,
        (1., Color::from_white_alpha(51)),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + 3.;
    let mut selected = None;
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        if ui.input(|i| i.key_pressed(egui::Key::ArrowRight))
            || response.clicked() && response.interact_pointer_pos().is_none()
        {
            selected = Some(at.map_or(0, |v| (v + 1) % names.len()));
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            selected = Some((at.unwrap_or(0) + names.len() - 1) % names.len());
        }
    }
    for (index, galley) in galleys.into_iter().enumerate() {
        let area =
            egui::Rect::from_min_size(pos2(x, rect.top() + 3.), vec2(galley.size().x + 28., 30.));
        let chosen = at == Some(index);
        if chosen {
            painter.rect_filled(area, 3, AMBER);
        } else if response.hover_pos().is_some_and(|pos| area.contains(pos)) {
            painter.rect_filled(area, 3, Color::from_white_alpha(25));
        }
        if response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|p| area.contains(p))
        {
            response.request_focus();
            selected = Some(index);
        }
        painter.galley_with_override_text_color(
            area.center() - galley.size() / 2.,
            galley,
            if chosen { INK } else { TEXT },
        );
        x = area.right();
    }
    selected.filter(|pos| Some(*pos) != at)
}

fn options(ui: &mut Ui, row: &Row) -> Option<Change> {
    match &row.control {
        Control::Choices(labels, at) => {
            let mut pick = None;
            let count = labels.iter().map(|s| s.chars().count()).sum::<usize>();
            if !labels.is_empty()
                && labels.len() <= 5
                && count <= 30
                && !matches!(row.id.as_str(), "Resolution" | "FrameCap")
            {
                pick = segments(ui, labels, *at);
            } else {
                let current = at
                    .and_then(|i| labels.get(i))
                    .map_or("Custom", String::as_str);
                egui::ComboBox::from_id_salt(&row.id)
                    .width(200.)
                    .selected_text(RichText::new(middle(current, 21)).monospace())
                    .show_ui(ui, |ui| {
                        for (index, name) in labels.iter().enumerate() {
                            if ui.selectable_label(*at == Some(index), name).clicked() {
                                pick = Some(index);
                            }
                        }
                    })
                    .response
                    .on_hover_text(current);
            }
            pick.filter(|i| Some(*i) != *at).map(Change::Choice)
        }
        Control::Track(low, high, value, words) => {
            let draft = ui.id().with("preview");
            let mut number = ui.data(|d| d.get_temp::<u8>(draft)).unwrap_or(*value);
            ui.monospace(if number != *value {
                number.to_string()
            } else {
                words.clone()
            });
            ui.spacing_mut().slider_width = 160.;
            ui.spacing_mut().interact_size.y = 22.;
            ui.spacing_mut().slider_rail_height = 6.;
            let visuals = ui.visuals_mut();
            visuals.slider_trailing_fill = true;
            visuals.selection.bg_fill = AMBER;
            let w = &mut visuals.widgets;
            for v in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                v.bg_fill = Color::from_rgb(143, 150, 162);
                v.fg_stroke = egui::Stroke::NONE;
            }
            w.inactive.bg_fill = Color::from_rgb(47, 49, 53);
            w.inactive.fg_stroke = egui::Stroke::new(3., Color::from_rgb(143, 150, 162));
            let slider = ui.add(egui::Slider::new(&mut number, *low..=*high).show_value(false));
            if slider.dragged() {
                ui.data_mut(|d| d.insert_temp(draft, number));
            } else {
                ui.data_mut(|d| d.remove::<u8>(draft));
                if (slider.changed() || slider.drag_stopped()) && number != *value {
                    return Some(Change::Number(number));
                }
            }
            None
        }
        Control::Steps(words, lower, higher) => step(ui, words, *lower, *higher).map(Change::Step),
    }
}

fn step(ui: &mut Ui, words: &str, lower: bool, higher: bool) -> Option<i8> {
    let plus = ui
        .add_enabled(higher, egui::Button::new("+").min_size(vec2(32., 32.)))
        .clicked();
    ui.monospace(words);
    let minus = ui
        .add_enabled(lower, egui::Button::new("−").min_size(vec2(32., 32.)))
        .clicked();
    if plus {
        Some(1)
    } else if minus {
        Some(-1)
    } else {
        None
    }
}

pub(super) fn toggle(ui: &mut Ui, selected: &mut bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(52., 28.), egui::Sense::click());
    entry_focus(&response);
    if response.clicked() {
        *selected = !*selected;
    }
    ui.painter().rect(
        rect,
        14,
        if *selected { AMBER } else { RAISED },
        (1., Color::from_white_alpha(51)),
        egui::StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        rect.center() + vec2(if *selected { 12. } else { -12. }, 0.),
        10.,
        if *selected { INK } else { BODY },
    );
}

impl Pages {
    pub(super) fn display(&mut self, ui: &mut Ui) {
        let compact = ui.ctx().screen_rect().height() < 680.;
        let height = if compact { 44. } else { 56. };
        let mut command = None;
        ui.spacing_mut().item_spacing.y = 0.;
        if self.advanced {
            let active = TABS
                .iter()
                .position(|tab| *tab == self.tab)
                .unwrap_or_default();
            let shortcut = ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Tab));
            if shortcut {
                let by = if ui.input(|i| i.modifiers.shift) {
                    TABS.len() - 1
                } else {
                    1
                };
                self.tab = TABS[(active + by) % TABS.len()].into();
            } else if let Some(index) = segments(ui, &TABS, Some(active)) {
                self.tab = TABS[index].into();
            }
            ui.add_space(10.);
        }
        let rows: Vec<_> = if self.advanced {
            self.state
                .rows
                .iter()
                .filter(|r| r.group == self.tab && !QUICK.contains(&r.id.as_str()))
                .collect()
        } else {
            QUICK
                .iter()
                .filter_map(|id| self.state.rows.iter().find(|r| r.id == *id))
                .collect()
        };
        if rows.is_empty() {
            ui.colored_label(MUTED, "Graphics settings are unavailable.");
        }
        for entry in rows {
            ui.push_id(&entry.id, |ui| {
                let response = row(ui, &entry.label, height, |ui| {
                    ui.add_enabled_ui(entry.locked.is_none(), |ui| {
                        if let Some(change) = options(ui, entry) {
                            command = Some(Request::Graphics {
                                id: entry.id.clone(),
                                change,
                            });
                        }
                    });
                });
                response.on_hover_text(&entry.help);
                if let Some(reason) = &entry.locked {
                    ui.colored_label(AMBER, reason);
                }
            });
        }
        if !self.advanced {
            let adapter = std::env::var("MERCS_ADAPTER").ok();
            let mut next = self.machine.clone();
            row(ui, "Graphics adapter", height, |ui| {
                if ui.add(secondary("DETECT", 88.)).clicked() {
                    command = Some(Request::Adapters);
                }
                ui.add_enabled_ui(adapter.is_none(), |ui| {
                    let name = adapter
                        .as_deref()
                        .or(next.adapter.as_deref())
                        .unwrap_or("Automatic")
                        .to_owned();
                    egui::ComboBox::from_id_salt("adapter")
                        .width(300.)
                        .selected_text(RichText::new(middle(&name, 33)).monospace())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut next.adapter, None, "Automatic");
                            for name in &self.adapters {
                                ui.selectable_value(&mut next.adapter, Some(name.clone()), name);
                            }
                        })
                        .response
                        .on_hover_text(name);
                });
            });
            if let Some(adapter) = adapter {
                ui.colored_label(AMBER, format!("MERCS_ADAPTER={adapter}"));
            }
            if next != self.machine {
                self.save(next);
            }
            row(ui, "VR", height, |ui| {
                if ui.add(secondary("VR OPTIONS", 150.)).clicked() {
                    self.advanced = true;
                    self.tab = "VR".into();
                }
            });
            divider(ui);
            ui.add_space(18.);
            ui.horizontal(|ui| {
                if ui.add(secondary("ALL GRAPHICS OPTIONS ›", 205.)).clicked() {
                    self.advanced = true;
                    self.tab = "DISPLAY".into();
                }
                ui.label(
                    RichText::new("Changes apply the next time the game starts.")
                        .monospace()
                        .size(11.)
                        .color(MUTED),
                );
            });
        } else {
            divider(ui);
        }
        if let Some(request) = command {
            self.request(request);
        }
    }

    pub(super) fn files(&mut self, ui: &mut Ui) {
        section(ui, "THE ORIGINAL");
        ui.horizontal(|ui| {
            let path = self.media.archive.display().to_string();
            ui.monospace(middle(&path, 50)).on_hover_text(path);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let change = ui.add(secondary("CHANGE FOLDER", 140.));
                entry_focus(&change);
                if change.clicked() {
                    self.choose_folder();
                }
                if ui.add(secondary("CHECK AGAIN", 116.)).clicked() {
                    self.request(Request::Find(Some(self.media.archive.clone())));
                }
            });
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            self.media_rows(ui, true);
        });
        if crate::machine::paths::env_path("MERCS_PRJ").is_some() {
            ui.colored_label(AMBER, "MERCS_PRJ overrides the remembered folder.");
        }
        section(ui, "OPENMERCS’ OWN FILES");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.update.is_none(), secondary("VERIFY", 90.))
                .clicked()
            {
                self.updater("verify");
            }
            if ui.add(secondary("REPAIR OPTIONS", 145.)).clicked() {
                self.page = Page::Updates;
            }
            ui.label(&self.status);
        });
        section(ui, "SAVES AND SETTINGS");
        for (label, path) in [
            ("Saves", &self.state.saves),
            ("Installation", &self.install.root),
        ] {
            ui.horizontal(|ui| {
                ui.label(label);
                ui.monospace(middle(&path.display().to_string(), 58))
                    .on_hover_text(path.display().to_string());
                if !path.as_os_str().is_empty()
                    && ui.add(secondary("OPEN FOLDER", 130.)).clicked()
                    && let Err(e) = open_folder(path)
                {
                    self.notice = e;
                }
            });
        }
        if let Some(space) = self.space {
            ui.label(format!(
                "{:.2} GiB free on the settings drive",
                space as f64 / 1073741824.
            ));
        }
    }

    pub(super) fn sound(&mut self, ui: &mut Ui) {
        let mut next = self.machine.clone();
        let old_track = self.pending_track;
        self.track_cards(ui);
        if self.pending_track == Track::Original {
            self.music_folder(ui);
            if self.state.originals.as_deref() == Some(Path::new(&self.music)) {
                if old_track != self.pending_track
                    || self.machine.soundtrack != Track::Original
                        && ui.add(secondary("USE ORIGINAL CD", 160.)).clicked()
                {
                    next.soundtrack = Track::Original;
                }
            } else {
                ui.colored_label(
                    AMBER,
                    "Check and save your CD music folder to use these tracks.",
                );
            }
        } else if old_track != self.pending_track {
            next.soundtrack = Track::Remade;
        }
        ui.label(RichText::new("The title and new careers use these defaults. Saved careers keep their own soundtrack and loop.").color(MUTED).size(14.));
        ui.spacing_mut().item_spacing.y = 0.;
        row(ui, "Loop each mission track without a gap", 56., |ui| {
            toggle(ui, &mut next.seamless)
        });
        let level = self.state.volume;
        let mut command = None;
        row(ui, "Music level on this machine", 56., |ui| {
            if let Some(by) = step(
                ui,
                &format!("{:.2}", level as f32 / 100.),
                level > 0,
                level < 100,
            ) {
                command = Some(Request::Sound {
                    volume: Some(level.saturating_add_signed(by * 5).min(100)),
                    library: None,
                    originals: None,
                });
            }
        });
        row(ui, "Enhanced sound effects", 56., |ui| {
            let names = ["original", "remade"];
            let current = names.iter().position(|v| *v == self.state.library);
            if let Some(index) = segments(ui, &names, current) {
                command = Some(Request::Sound {
                    library: Some(names[index].into()),
                    volume: None,
                    originals: None,
                });
            }
        });
        divider(ui);
        if next != self.machine && !self.busy() {
            self.save(next);
            self.pending_track = self.machine.soundtrack;
        } else if let Some(request) = command {
            self.request(request);
        }
    }

    pub(super) fn rules(&mut self, ui: &mut Ui) {
        let mut next = self.machine.clone();
        row(
            ui,
            "Default rules for new careers and Instant Action",
            56.,
            |ui| {
                let active = usize::from(next.preset == Preset::Enhanced);
                if let Some(index) = segments(ui, &["Classic", "Enhanced"], Some(active)) {
                    next.preset = [Preset::Classic, Preset::Enhanced][index];
                }
            },
        );
        reading(
            ui,
            "Classic follows the original rules. Enhanced includes the project’s simulation corrections. Loading a career restores the rules saved with it.",
        );
        if !self.state.overrides.is_empty() {
            ui.colored_label(AMBER, &self.state.overrides);
        }
        divider(ui);
        if next != self.machine {
            self.save(next);
        }
        if ui.add(secondary("SOUNDTRACK", 130.)).clicked() {
            self.page = Page::Sound;
        }
    }

    pub(super) fn controls(&mut self, ui: &mut Ui) {
        reading(
            ui,
            "Keyboard and mouse, gamepads, flight sticks, throttles and pedals, and VR controllers",
        );
        section(ui, "GAMEPAD");
        ui.label(format!(
            "{} saved pad bindings. Device detection runs in the game.",
            self.state.bindings.len()
        ));
        divider(ui);
        ui.horizontal(|ui| {
            let controls = ui.add(secondary("OPEN CONTROLS IN THE GAME", 240.));
            entry_focus(&controls);
            if controls.clicked() {
                self.play("controls");
            }
            ui.label(
                RichText::new("No binding is changed here.")
                    .monospace()
                    .size(11.)
                    .color(MUTED),
            );
        });
        ui.collapsing("SAVED BINDINGS", |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            for (action, binding) in &self.state.bindings {
                row(ui, action, 44., |ui| {
                    ui.monospace(binding);
                });
            }
        });
    }
}
