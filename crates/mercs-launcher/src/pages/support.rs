//! Local reports, maintenance consent, multiplayer entry and bundled licences.
use super::settings::{row, toggle};
use super::setup::{field, reading, secondary, section};
use super::*;

use mercs_shell::about::{self, LICENSES, License};

fn card() -> egui::Frame {
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(20, 18))
        .fill(RAISED)
        .corner_radius(6)
        .stroke((1., Color::from_white_alpha(20)))
}

fn license_text(ui: &mut Ui, index: License, license: &str) {
    egui::Frame::NONE
        .fill(RAISED)
        .inner_margin(12)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(index)
                .max_height(300.)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let body = RichText::new(license).monospace().size(12.);
                    ui.add(egui::Label::new(body).wrap().selectable(true));
                    let scroll = ui.input(|i| {
                        if i.key_pressed(egui::Key::PageDown) {
                            -250.
                        } else if i.key_pressed(egui::Key::PageUp) {
                            250.
                        } else {
                            0.
                        }
                    });
                    if scroll != 0. {
                        ui.scroll_with_delta(vec2(0., scroll));
                    }
                });
        });
}

impl Pages {
    pub(super) fn network(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 16.;
        ui.columns(2, |cols| {
            card().show(&mut cols[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(text("DEDICATED SERVER", 20.).color(Color::WHITE));
                reading(
                    ui,
                    "Set the rules, teams, port and listing in the server window.",
                );
                ui.add_space(30.);
                let host = ui.add(secondary("HOST A DEDICATED SERVER", 220.));
                entry_focus(&host);
                if host.clicked() {
                    self.play("server");
                }
            });
            card().show(&mut cols[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(text("DIRECT CONNECT", 20.).color(Color::WHITE));
                ui.label("Address");
                let input = ui.add(field(
                    &mut self.address,
                    "Host or host:port (default 47100)",
                    ui.available_width(),
                ));
                if primary(ui, "JOIN")
                    || input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    self.play("join");
                }
            });
        });
        ui.add_space(14.);
        if ui
            .add(secondary("OPEN MULTIPLAYER IN THE GAME", 258.))
            .clicked()
        {
            self.play("multiplayer");
        }
        let profile = self.profile_name();
        ui.horizontal(|ui| {
            if ui.add(secondary("ADDONS ›", 104.)).clicked() {
                self.page = Page::Addons;
            }
            if self.safe_mode() {
                ui.monospace("Safe mode   ·   ADDONS disabled");
            } else {
                ui.monospace(format!("Active profile   {}", middle(&profile, 50)))
                    .on_hover_text(profile);
            }
        });
        ui.label("Use the game to browse servers, enter a password or join a co-op lobby.");
    }

    pub(super) fn updates(&mut self, ui: &mut Ui) {
        let free = self.free();
        let idle = free && self.update.is_none();
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                section(ui, "INSTALLED");
                ui.monospace(&self.install.version);
                ui.monospace(mercs_net::BUILD);
            });
            match self.transfer.draw(ui) {
                Some(pressed) => self.ask(pressed),
                None => {
                    ui.label(&self.status);
                }
            }
            if self.offer.is_some() {
                ui.add_enabled_ui(free, |ui| {
                    ui.horizontal(|ui| {
                        let apply = ui.add(
                            egui::Button::new(text("RESTART TO FINISH", 17.).color(INK))
                                .fill(AMBER)
                                .min_size(vec2(208., 44.)),
                        );
                        entry_focus(&apply);
                        if apply.clicked() {
                            self.ask_confirmation("apply", apply.id);
                        }
                        if ui.add(secondary("LATER", 84.)).clicked() {
                            self.page = Page::Home;
                            self.focus = true;
                        }
                    });
                });
            }
            let detail = "Updates download and verify first, and you can play meanwhile. You choose when to install and restart.";
            ui.label(RichText::new(detail).monospace().size(11.).color(MUTED));
        });
        ui.add_space(12.);
        let mut next = self.machine.clone();
        ui.add_enabled_ui(free, |ui| {
            row(ui, "Download available updates at startup", 56., |ui| {
                toggle(ui, &mut next.check_updates)
            });
        });
        if next != self.machine {
            self.save(next);
        }
        ui.add_enabled_ui(idle, |ui| {
            row(ui, "Check and download updates", 56., |ui| {
                if ui.add(secondary("CHECK NOW", 120.)).clicked() {
                    self.updater("check");
                }
            });
            section(ui, "MAINTENANCE");
            ui.horizontal_wrapped(|ui| {
                if ui.add(secondary("VERIFY", 94.)).clicked() {
                    self.updater("verify");
                }
                for (action, title) in [("repair", "REPAIR"), ("rollback", "ROLL BACK")] {
                    let button = ui.add(secondary(title, 114.));
                    if button.clicked() {
                        self.ask_confirmation(action, button.id);
                    }
                }
            });
        });
    }

    pub(super) fn ask_confirmation(&mut self, action: &'static str, id: egui::Id) {
        self.confirmation = Some(action);
        self.return_focus = Some(id);
        self.modal_opening = true;
    }

    pub(super) fn reports(&mut self, ui: &mut Ui) {
        ui.label("What happened?");
        let description = ui.add(
            egui::TextEdit::multiline(&mut self.description)
                .desired_width(f32::INFINITY)
                .desired_rows(4)
                .margin(egui::Margin::symmetric(14, 12))
                .char_limit(3000),
        );
        entry_focus(&description);
        if description.changed() {
            self.report.clear();
        }
        ui.add_space(12.);
        section(ui, "WHAT IS SAVED");
        reading(
            ui,
            "A local ZIP contains recent logs, system details and settings with account and computer names scrubbed. Your description is saved separately. Remove personal details before sharing. Nothing is uploaded.",
        );
        let enabled = self.state.logs.is_some();
        card().show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.monospace(mercs_net::BUILD);
            if let Some(logs)=&self.state.logs{ui.monospace(logs.display().to_string());}
            else{ui.colored_label(AMBER,"Logs are unavailable. Start the game with logging enabled before exporting a report.");}
            if !self.report.is_empty(){ui.monospace(&self.report);}
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled_ui(enabled, |ui| primary(ui, "EXPORT LOCALLY"))
                .inner
            {
                self.report.clear();
                self.request(Request::Report(self.description.clone()));
            }
            if let Some(logs) = &self.state.logs
                && ui.add(secondary("OPEN THE LOGS FOLDER", 202.)).clicked()
            {
                self.notice = open_folder(logs).err().unwrap_or_default();
            }
            if ui.add(secondary("CANCEL", 94.)).clicked() {
                self.description.clear();
                self.report.clear();
                self.page = Page::Home;
                self.focus = true;
            }
        });
    }

    pub(super) fn about(&mut self, ui: &mut Ui) {
        let (logo, _) = ui.allocate_exact_size(vec2(260., 22.), egui::Sense::hover());
        ui.painter()
            .image(self.logo.id(), logo, wordmark_uv(), Color::WHITE);
        ui.horizontal_wrapped(|ui| {
            ui.monospace(&self.install.version);
            ui.monospace(mercs_net::BUILD);
        });
        section(ui, "OPENMERCS");
        entry_focus(&crate::ui::about_credits(ui, |s| RichText::new(s)));
        ui.label(about::RIGHTS);
        ui.label(about::ENGINE);
        ui.label(about::STATUS);
        ui.label(about::SCOPE);
        self.license_button(ui, License::Engine, about::VIEW_GPL);
        egui::CollapsingHeader::new(text(about::TEAM, 16.).color(AMBER)).show(ui, |ui| {
            for name in about::NAMES {
                ui.label(name);
            }
        });
        section(ui, "THIRD-PARTY LICENCES");
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            for (index, (name, _)) in LICENSES.iter().enumerate() {
                row(ui, name, 44., |ui| {
                    self.license_button(ui, License::ThirdParty(index), "VIEW LICENCE");
                });
            }
        });
    }

    fn license_button(&mut self, ui: &mut Ui, license: License, label: &str) {
        let button = ui.add(egui::Button::new(text(label, 14.)).min_size(vec2(116., 36.)));
        entry_focus(&button);
        if button.clicked() {
            self.license = Some(license);
            self.modal_opening = true;
            self.return_focus = Some(button.id);
        }
    }

    pub(super) fn modal(&mut self, ctx: &egui::Context) {
        if self.confirmation.is_none() && self.license.is_none() {
            // egui suppresses underlying widgets through the pass which closes the modal.
            if let Some(id) = self.return_focus.take() {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            return;
        }
        let mut close = false;
        let mut accept = false;
        let open = std::mem::take(&mut self.modal_opening);
        let modal = egui::Modal::new(egui::Id::new("launcher modal"))
            .frame(card().fill(Color::from_rgb(20, 22, 26)))
            .backdrop_color(Color::from_black_alpha(153))
            .show(ctx, |ui| {
                ui.set_width(560.);
                if let Some(index) = self.license {
                    let (name, license) = index.text();
                    ui.label(text(name, 22.).color(Color::WHITE));
                    license_text(ui, index, license);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let back = ui.add(secondary("BACK", 78.));
                            back.request_focus();
                            ui.memory_mut(|m| {
                                m.set_focus_lock_filter(
                                    back.id,
                                    egui::EventFilter {
                                        tab: true,
                                        ..Default::default()
                                    },
                                )
                            });
                            close = back.clicked() && !open;
                        });
                    });
                } else if let Some(action) = self.confirmation {
                    let cancelling = action == "cancel";
                    let title = if cancelling {
                        "CANCEL THE DOWNLOAD?".into()
                    } else {
                        action.to_uppercase()
                    };
                    ui.label(text(&title, 22.).color(Color::WHITE));
                    let throwing = self.transfer.cancelling();
                    reading(
                        ui,
                        match action {
                            "cancel" => &throwing,
                            "repair" => "Restore damaged application files from the local package?",
                            "rollback" => "Older builds may not read newer saves. Roll back?",
                            _ => "Apply the verified update and restart OpenMercs?",
                        },
                    );
                    ui.horizontal(|ui| {
                        let cancel = ui.add(secondary(
                            if cancelling { "KEEP IT" } else { "CANCEL" },
                            108.,
                        ));
                        if open {
                            cancel.request_focus();
                        }
                        close = cancel.clicked();
                        accept = ui
                            .add_enabled_ui(
                                cancelling || !self.busy() && self.lease.is_some(),
                                |ui| {
                                    primary(
                                        ui,
                                        if cancelling {
                                            "CANCEL DOWNLOAD"
                                        } else {
                                            "CONFIRM"
                                        },
                                    )
                                },
                            )
                            .inner
                            && !open;
                    });
                }
            });
        if close || modal.should_close() {
            self.confirmation = None;
            self.license = None;
            ctx.request_repaint();
        } else if accept && let Some(action) = self.confirmation.take() {
            self.return_focus = None;
            // A running download hears it. One that waits has nobody at work.
            if action != "cancel" || !self.transfer.order(super::Ask::Cancel) {
                self.updater(action);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn about_keyboard_opens_scrolls_and_closes_a_licence() {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(600.);
        let mut pages = Pages::new(Install::here().unwrap(), host.context());
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        pages.page = Page::About;
        let mut step = |key: egui::Key| {
            host.push_key(key);
            for _ in 0..3 {
                let _ = host.run((960, 600), |ctx| pages.draw(ctx));
            }
            let focus = host
                .context()
                .memory(|m| m.focused())
                .and_then(|id| host.context().read_response(id));
            (pages.license, focus.map(|r| (r.id, r.rect)))
        };
        for expected in [License::Engine, License::ThirdParty(0)] {
            let opener = (0..22)
                .find_map(|_| {
                    step(egui::Key::Tab)
                        .1
                        .filter(|(_, rect)| rect.left() > 184. && (rect.width() - 116.).abs() < 1.)
                })
                .unwrap();
            assert_eq!(step(egui::Key::Enter).0, Some(expected));
            let back = step(egui::Key::PageDown).1.unwrap();
            assert_ne!(back.0, opener.0);
            assert_eq!(step(egui::Key::Tab).1.unwrap().0, back.0);
            let (license, focus) = step(egui::Key::Escape);
            assert_eq!(license, None);
            assert_eq!(focus.unwrap().0, opener.0);
        }
    }
}
