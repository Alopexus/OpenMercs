// **The commander's CO-OP tab, drawn** (ADR 0222 §11): the career's
// panels and buttons over the client's co-op host (`crate::coop_host`).
//
// Not hosting: what the tab is for and HOST CO-OP. Hosting: where the lobby
// listens and STOP; the players waiting to join (ADMIT, TURN AWAY); the
// lance, each player's Mech with ASSIGN MECH from the bay, the allowance
// with its steps and the Ready mark; the requests (GRANT, IGNORE); the chat
// and the commander's own line. LAUNCH is not here: it stays on the
// contract's briefing, which fills the lance from this roster.

use super::*;

use mercs_campaign::coop::{Allowance, PlayerKey};
use mercs_coop::page::{CommanderPage, LanceRow, allowance_text, c_bills, step_allowance};
use mercs_net::coop::MechHome;

/// The tab's page.
pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    archive: &Archive,
    notice: &mut Option<String>,
) {
    if notice.is_some() {
        bottom_bar(context, shell, &notice.clone(), |_, _| {});
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().inner_margin(theme::frame::MARGIN))
        .show(context, |ui| {
            crate::coop_host::with(|host| match host.page(shell) {
                None => not_hosting(ui, shell, archive, host),
                Some(page) => hosting(ui, shell, host, &page),
            });
        });
}

fn not_hosting(
    ui: &mut Ui,
    shell: &mut Shell,
    archive: &Archive,
    host: &mut crate::coop_host::Host,
) {
    panel(ui, "Co-operative campaign", |ui| {
        body(
            ui,
            "Assign Mechs and refit budgets to up to three guests.",
        );
        ui.add_space(12.0);
        // Where the lobby listens (ADR 0291): every address, or one of
        // this machine's; a press steps to the next and remembers it.
        section_label(ui, "Listen on");
        let picker = host.picker();
        ui.horizontal(|ui| {
            if picker.lever {
                data(ui, &picker.label);
            } else if glass(ui, &picker.label) {
                host.pick_next();
            }
            muted(ui, "Missions use the next port.");
        });
        let picker = host.picker();
        muted(ui, &picker.join);
        ui.add_space(12.0);
        section_label(ui, "Lobby password");
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut host.password)
                    .password(true)
                    .font(ui::font_id(&type_ramp::BODY))
                    .desired_width(280.0)
                    .hint_text("none"),
            );
            crate::osk::offer_with(
                ui.ctx(),
                &field,
                "Password",
                &host.password,
                true,
                Vec::new(),
            );
            muted(
                ui,
                "One password for lobby and mission.",
            );
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let listed = if host.list_online { "ON" } else { "OFF" };
            if glass(ui, &format!("LIST ON THE INTERNET: {listed}")) {
                host.list_online = !host.list_online;
            }
            muted(
                ui,
                "Listed until launch. Passworded games show a lock.",
            );
        });
        if host.list_online && !host.password.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let hidden = if host.hide_locked { "ON" } else { "OFF" };
                if glass(ui, &format!("HIDE A LOCKED LOBBY: {hidden}")) {
                    host.hide_locked = !host.hide_locked;
                }
                muted(
                    ui,
                    "Hidden lobbies require a direct address.",
                );
            });
        }
        ui.add_space(12.0);
        if primary(ui, "HOST CO-OP") {
            match host.start(shell, archive.bytes()) {
                Ok(_) => {}
                Err(why) => host.error = Some(why),
            }
        }
        if let Some(why) = &host.error {
            ui.add_space(8.0);
            label(ui, &type_ramp::BODY_SMALL, palette::MONEY_NEG, why);
        }
    });
}

fn hosting(
    ui: &mut Ui,
    shell: &mut Shell,
    host: &mut crate::coop_host::Host,
    page: &CommanderPage,
) {
    ui.horizontal(|ui| {
        section_label(ui, "Hosting");
        // Where a friend joins, never the wildcard it listens on.
        data(
            ui,
            &host.join_line().unwrap_or_else(|| page.address.to_string()),
        );
        if let Some(contract) = &page.contract {
            muted(ui, &format!("contract {contract}"));
        }
        if let Some(line) = host.listing_line() {
            muted(ui, &line);
        }
        if page.in_flight {
            label(
                ui,
                &type_ramp::BODY_SMALL,
                palette::AMBER,
                "MISSION IN FLIGHT",
            );
        } else if page.all_ready && page.lance.iter().any(|r| r.key.is_some()) {
            label(ui, &type_ramp::BODY_SMALL, palette::AMBER, "ALL READY");
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if danger(ui, "STOP") {
                host.stop();
            }
        });
    });
    if host.lobby().is_none() {
        return;
    }
    ui.add_space(12.0);
    ui.columns(2, |columns| {
        let (left, right) = columns.split_at_mut(1);
        let (left, right) = (&mut left[0], &mut right[0]);
        if !page.waiting.is_empty() {
            panel(left, "Waiting to join", |ui| {
                for waiting in &page.waiting {
                    ui.horizontal(|ui| {
                        body(ui, &waiting.name);
                        muted(ui, &short_key(&waiting.key));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if glass(ui, "TURN AWAY") {
                                if let Some(l) = host.lobby() {
                                    l.turn_away(&waiting.key);
                                }
                            }
                            if primary(ui, "ADMIT") {
                                if let Some(l) = host.lobby() {
                                    if !l.admit(shell, &waiting.key) {
                                        host.error = Some(format!(
                                            "{} could not be admitted: the crew holds its eight.",
                                            waiting.name
                                        ));
                                    }
                                }
                            }
                        });
                    });
                }
            });
            left.add_space(12.0);
        }
        panel(left, "Lance", |ui| {
            for row in &page.lance {
                lance_row(ui, shell, host, page, row);
                ui.add_space(6.0);
            }
            if let Some(words) = page.aerotech {
                muted(ui, words);
            }
        });
        if !page.requests.is_empty() {
            left.add_space(12.0);
            panel(left, "Requests", |ui| {
                for request in &page.requests {
                    ui.horizontal(|ui| {
                        body(
                            ui,
                            &format!("{} asks for the {}", request.name, request.designation),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if glass(ui, "IGNORE") {
                                if let Some(l) = host.lobby() {
                                    l.ignore(&request.key);
                                }
                            }
                            if primary(ui, "GRANT") {
                                if let Some(l) = host.lobby() {
                                    l.assign(shell, &request.key, request.mech);
                                }
                            }
                        });
                    });
                }
            });
        }
        if let Some(why) = &host.error {
            left.add_space(8.0);
            label(left, &type_ramp::BODY_SMALL, palette::MONEY_NEG, why);
        }
        chat(right, shell, host, page);
    });
}

fn lance_row(
    ui: &mut Ui,
    shell: &mut Shell,
    host: &mut crate::coop_host::Host,
    page: &CommanderPage,
    row: &LanceRow,
) {
    let r = &row.row;
    ui.horizontal(|ui| {
        let who = if r.commander {
            format!("{} (you)", r.name)
        } else if r.player {
            r.name.clone()
        } else {
            format!("{} (AI)", r.name)
        };
        body(ui, &who);
        data(ui, &mercs_coop::page::mech_words(r));
        if r.player {
            let mark = match (r.connected, r.ready) {
                (false, _) => "offline",
                (true, true) => "ready",
                (true, false) => "not ready",
            };
            muted(ui, mark);
        }
    });
    let Some(key) = row.key else {
        return;
    };
    if let Some(words) = row.note {
        muted(ui, words);
    }
    ui.horizontal(|ui| {
        let allowance = row.allowance.unwrap_or(Allowance::Limit(0));
        muted(ui, "allowance");
        if glass(ui, "-") {
            set_allowance(shell, host, &key, step_allowance(allowance, false));
        }
        data(ui, &allowance_text(allowance));
        if glass(ui, "+") {
            set_allowance(shell, host, &key, step_allowance(allowance, true));
        }
        if row.spent > 0 {
            muted(ui, &format!("spent {}", c_bills(row.spent)));
        }
        let open = host.assigning == Some(key);
        if glass(ui, if open { "CLOSE" } else { "ASSIGN MECH" }) {
            host.assigning = if open { None } else { Some(key) };
        }
    });
    if host.assigning == Some(key) {
        ui.indent(("assign", short_key(&key)), |ui| {
            for bay in &page.bay {
                let taken = !bay.crewed_by.is_empty() && bay.crewed_by != r.name;
                let text = if bay.crewed_by.is_empty() {
                    bay.designation.clone()
                } else {
                    format!("{}  ({})", bay.designation, bay.crewed_by)
                };
                if glass_enabled(ui, &text, !taken) {
                    if let Some(l) = host.lobby() {
                        l.assign(shell, &key, bay.mech);
                    }
                    host.assigning = None;
                }
            }
        });
    }
}

fn set_allowance(
    shell: &mut Shell,
    host: &mut crate::coop_host::Host,
    key: &PlayerKey,
    allowance: Allowance,
) {
    if let Some(l) = host.lobby() {
        l.set_allowance(shell, key, allowance);
    }
}

fn chat(ui: &mut Ui, shell: &mut Shell, host: &mut crate::coop_host::Host, page: &CommanderPage) {
    panel(ui, "Chat", |ui| {
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if page.chat.is_empty() {
                    muted(ui, "Nothing said yet.");
                }
                for (from, text) in &page.chat {
                    body(ui, &format!("{from}: {text}"));
                }
            });
        ui.add_space(8.0);
        let mut send = false;
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut host.draft)
                    .font(ui::font_id(&type_ramp::BODY))
                    .desired_width(ui.available_width() - 90.0)
                    .hint_text("Say to the lance"),
            );
            let lines = page.chat.iter().map(|(from, text)| format!("{from}: {text}")).collect();
            crate::osk::offer_with(ui.ctx(), &field, "Say", &host.draft, false, lines);
            send |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            send |= glass(ui, "SEND");
        });
        if send {
            let text = std::mem::take(&mut host.draft);
            if let Some(l) = host.lobby() {
                l.say(shell, &text);
            }
        }
    });
}

fn short_key(key: &PlayerKey) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", key[0], key[1], key[2], key[3])
}

/// **The co-op panel on the commander's debrief** (ADR 0222 §6, §11): the
/// shared debrief's lines, each player's kills and how their Mech came home,
/// beside single player's debrief; nothing when the last mission was not a
/// co-op one.
pub(super) fn debrief_panel(context: &egui::Context) {
    let Some(debrief) = crate::coop_host::with(|h| h.debrief.clone()) else {
        return;
    };
    egui::SidePanel::right("coop-debrief")
        .resizable(false)
        .exact_width(300.0)
        .frame(egui::Frame::new().inner_margin(theme::frame::MARGIN))
        .show(context, |ui| {
            panel(ui, "Co-op lance", |ui| {
                let verdict = if debrief.success {
                    "Mission succeeded"
                } else {
                    "Mission failed"
                };
                muted(ui, verdict);
                ui.add_space(8.0);
                for line in &debrief.lines {
                    ui.horizontal(|ui| {
                        body(ui, &line.name);
                        data(ui, &format!("{} kills", line.kills));
                    });
                    let (fate, ink) = match line.mech {
                        MechHome::Whole => ("In hangar", palette::TEXT_MUTED),
                        MechHome::Destroyed => ("Mech destroyed, home for repair", palette::AMBER),
                        MechHome::Lost => ("Mech lost: its engine destroyed", palette::MONEY_NEG),
                        MechHome::Contract => ("Flew the contract's own Mech", palette::TEXT_MUTED),
                        MechHome::Loan => ("Flew the Savannah Master on loan", palette::TEXT_MUTED),
                    };
                    label(ui, &type_ramp::BODY_SMALL, ink, fate);
                    ui.add_space(6.0);
                }
            });
        });
}
