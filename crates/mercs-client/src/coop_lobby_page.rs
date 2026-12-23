// **A player's co-op lobby, drawn** (ADR 0222 §11): the MULTIPLAYER
// page's body and footer while a lobby is held (`crate::coop_remote`), in
// the menu pages' look. One page of four panes: the lance on the left with
// the player's own Mech under it (MECHLAB, ASK FOR ANOTHER); the contract
// and its briefing on the right, the last mission's debrief in its place
// until the commander chooses the next; chat; READY and LEAVE in the
// footer.

use super::menu_pages::{Kind, action, field, note, section};
use super::*;

use crate::coop_remote::{Assignment, guest};
use mercs_coop::remote::Standing;
use mercs_net::coop::{CoopState, MechHome, RosterRow};

/// The page's body.
pub(super) fn body(ui: &mut Ui) {
    crate::coop_remote::with(|lobby| {
        if let Some(at) = lobby.connecting() {
            note(ui, &format!("Joining the co-op lobby at {at}\u{2026}"));
            return;
        }
        if let Some(why) = lobby.error.clone() {
            ui.label(
                RichText::new(why)
                    .font(ui::font_id(&type_ramp::BODY))
                    .color(colour(palette::DANGER)),
            );
            ui.add_space(12.0);
        }
        let Some(remote) = lobby.remote() else {
            return;
        };
        let crew = match remote.standing().clone() {
            Standing::Admitted { crew } => crew,
            Standing::Hello | Standing::Waiting => {
                note(
                    ui,
                    "Connected. Waiting for the commander to admit you to his crew.",
                );
                return;
            }
            Standing::Refused(_) | Standing::Lost(_) => return,
        };
        let Some(state) = remote.state().cloned() else {
            note(ui, "Admitted. Waiting for the lobby's roster.");
            return;
        };
        let debrief = remote.debrief().cloned();
        let called_off = remote.called_off();
        let chat = remote.chat().to_vec();
        let refit = remote.refit().cloned();
        let waiting = remote.refit_waiting();
        let changed = remote.changed().map(str::to_owned);
        let mut ask = None;
        note(
            ui,
            &format!(
                "{}: {} C-bills. The commander chooses the contract and launches.",
                state.company,
                mercs_coop::page::c_bills(state.balance)
            ),
        );
        ui.add_space(16.0);
        // The commander changed her Mech: said until she marks ready.
        if let Some(changed) = &changed {
            ui.label(
                RichText::new(changed)
                    .font(ui::font_id(&type_ramp::BODY))
                    .color(colour(palette::AMBER)),
            );
            ui.add_space(8.0);
        }
        // He called the last mission off: said until it launches again.
        if called_off {
            ui.label(
                RichText::new(mercs_coop::page::CALLED_OFF)
                    .font(ui::font_id(&type_ramp::BODY))
                    .color(colour(palette::AMBER)),
            );
            ui.add_space(8.0);
        }
        ui.columns(2, |columns| {
            let (left, right) = columns.split_at_mut(1);
            let (left, right) = (&mut left[0], &mut right[0]);
            lance(left, &state);
            left.add_space(16.0);
            ask = own_mech(
                left,
                &state,
                crew,
                &mut lobby.asking,
                &mut lobby.open_lab,
                waiting,
                refit.as_ref(),
            );
            contract(right, &state, debrief.as_ref());
        });
        ui.add_space(16.0);
        section(ui, "Chat");
        for (from, text) in chat.iter().rev().take(8).rev() {
            note(ui, &format!("{from}: {text}"));
        }
        let said = field(ui, "Say to the lance", &mut lobby.draft, "");
        // The keyboard's CHAT strip: the chat's last lines.
        let lines = chat
            .iter()
            .map(|(from, text)| format!("{from}: {text}"))
            .collect();
        crate::osk::offer_with(
            ui.ctx(),
            &said,
            "Say to the lance",
            &lobby.draft,
            false,
            lines,
        );
        let send = (said.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            || (ui::touch::kit::fitted(ui.ctx()) && action(ui, "SEND", Kind::Secondary));
        let text = if send {
            std::mem::take(&mut lobby.draft)
        } else {
            String::new()
        };
        if let Some(remote) = lobby.remote() {
            if !text.trim().is_empty() {
                remote.say(mercs_coop::page::clip_chat(text.trim()));
            }
            if let Some(mech) = ask {
                remote.ask_for(mech);
            }
        }
        if send || ask.is_some() {
            lobby.asking = false;
            lobby.touched();
        }
    });
}

fn lance(ui: &mut Ui, state: &CoopState) {
    section(ui, "Lance");
    for row in &state.roster {
        note(ui, &lance_line(row));
    }
}

/// One roster row as the lance pane writes it.
pub(crate) fn lance_line(row: &RosterRow) -> String {
    let who = if row.commander {
        format!("{} (commander)", row.name)
    } else if row.player {
        row.name.clone()
    } else {
        format!("{} (AI)", row.name)
    };
    let mech = mercs_coop::page::mech_words(row);
    let mark = match (row.player, row.connected, row.ready) {
        (false, ..) => "",
        (true, false, _) => "  offline",
        (true, true, true) => "  READY",
        (true, true, false) => "",
    };
    format!("{who}: {mech}{mark}")
}

/// The player's own Mech, MECHLAB and ASK FOR ANOTHER; the bay's Mech asked
/// for, if one was pressed.
fn own_mech(
    ui: &mut Ui,
    state: &CoopState,
    crew: i32,
    asking: &mut bool,
    lab: &mut Option<Assignment>,
    waiting: bool,
    refit: Option<&Result<i32, String>>,
) -> Option<i32> {
    section(ui, "Your Mech");
    let me = guest(state, crew);
    match me.and_then(|r| r.mech.as_ref()) {
        Some(_) if me.is_some_and(|row| row.loan) => {
            note(
                ui,
                &me.map(mercs_coop::page::mech_words).unwrap_or_default(),
            );
            note(
                ui,
                "The commander has given you no Mech, so you fly this hovercraft for the mission. Losing it costs nothing.",
            );
            if state.bay.iter().any(|b| b.crewed_by.is_empty()) {
                note(
                    ui,
                    "The company has a Mech nobody crews: you can ask for it.",
                );
            }
        }
        Some((_, name)) => note(ui, name),
        None if state
            .contract
            .as_ref()
            .is_some_and(|(name, _)| mercs_shell::Shell::coop_supplies_craft(name)) =>
        {
            note(ui, "This contract supplies your Mech.")
        }
        None => note(ui, "None yet: ask the commander for one."),
    }
    if let Some(row) = me {
        let left = row
            .allowance_left
            .map_or_else(|| "unlimited".to_owned(), mercs_coop::page::c_bills);
        note(ui, &format!("Refit allowance left: {left}"));
    } else {
        note(ui, "Waiting for your roster entry and refit allowance.");
    }
    if waiting {
        note(ui, "Refit sent: waiting for the commander.");
    }
    match refit {
        Some(Ok(cost)) => note(
            ui,
            &format!(
                "Refit accepted: {} C-bills.",
                mercs_coop::page::c_bills(*cost)
            ),
        ),
        Some(Err(why)) => note(ui, &format!("Refit refused: {why}")),
        None => {}
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        // The player's own Mechlab (C12f); while the lobby takes no refits
        // (between a contract's missions) it sets weapon groups alone, and
        // the button says so.
        let assignment = Assignment::current(state, crew);
        let open = assignment.is_some() && !waiting;
        if ui
            .add_enabled_ui(open, |ui| {
                let groups = assignment.as_ref().is_some_and(Assignment::groups_only);
                let words = if groups { "WEAPON GROUPS" } else { "MECHLAB" };
                action(ui, words, Kind::Secondary)
            })
            .inner
        {
            *lab = assignment;
        }
        if action(
            ui,
            if *asking { "CLOSE" } else { "ASK FOR ANOTHER" },
            Kind::Secondary,
        ) {
            *asking = !*asking;
        }
    });
    let mut asked = None;
    if *asking {
        let free: Vec<_> = state
            .bay
            .iter()
            .filter(|b| b.crewed_by.is_empty())
            .collect();
        if free.is_empty() {
            note(ui, "Every Mech in the bay is crewed.");
        }
        for bay in free {
            if action(ui, &bay.designation, Kind::Secondary) {
                asked = Some(bay.mech);
            }
        }
    }
    asked
}

fn contract(
    ui: &mut Ui,
    state: &CoopState,
    debrief: Option<&(bool, Vec<mercs_net::coop::DebriefLine>)>,
) {
    if let Some((success, lines)) = debrief {
        section(ui, "Debrief");
        note(
            ui,
            if *success {
                "Mission succeeded."
            } else {
                "Mission failed."
            },
        );
        for line in lines {
            let fate = match line.mech {
                MechHome::Whole => "In hangar",
                MechHome::Destroyed => "Mech destroyed, home for repair",
                MechHome::Lost => "Mech lost: its engine destroyed",
                MechHome::Contract => "Flew the contract's own Mech",
                MechHome::Loan => "Flew the Savannah Master on loan",
            };
            note(ui, &format!("{}: {} kills. {fate}.", line.name, line.kills));
        }
        return;
    }
    section(ui, "Contract");
    match &state.contract {
        None => note(ui, "The commander has not chosen a contract yet."),
        Some((name, briefing)) => {
            note(ui, name);
            if briefing.trim().is_empty() {
                note(ui, "No briefing available.");
            } else {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| note(ui, briefing));
            }
        }
    }
}

/// The page's footer: READY and LEAVE.
pub(super) fn footer(ui: &mut Ui) {
    crate::coop_remote::with(|lobby| {
        ui.add_space(16.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if action(ui, "LEAVE", Kind::Secondary) {
                lobby.leave();
                lobby.error = None;
                return;
            }
            let admitted = lobby
                .remote()
                .is_some_and(|r| matches!(r.standing(), Standing::Admitted { .. }));
            if admitted && let Some(remote) = lobby.remote() {
                let ready = remote.ready();
                // **The button says where the player stands** (the owner,
                // 2026-11-29): NOT READY in red until pressed, READY in
                // amber once they are; pressing it changes it.
                let (text, kind) = if ready {
                    ("READY", Kind::Primary)
                } else {
                    ("NOT READY", Kind::Danger)
                };
                if action(ui, text, kind) {
                    remote.set_ready(!ready);
                    lobby.touched();
                }
            }
        });
    });
}
