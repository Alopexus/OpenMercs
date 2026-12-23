//! **The commander's co-op page as a view-model** (ADR 0222 §4, §11): what
//! the client's CO-OP tab draws, made from the lobby and the career, and
//! nothing the client must work out for itself. The players waiting to
//! join, the lance (each row's key for the page's buttons, the allowance
//! and what it has left), the requests with the Mech's designation, the
//! bay to assign from, the chat, and whether a mission is in flight.

use std::net::SocketAddr;

use mercs_campaign::career::Identity;
use mercs_campaign::coop::{Allowance, PlayerKey};
use mercs_net::coop::{BayRow, RosterRow};
use mercs_net::msg::MAX_CHAT_BYTES;
use mercs_shell::Shell;

use crate::lobby::{Admission, CoopLobby, bay_rows};

/// The allowance's steps on the page's `-` and `+`, in C-bills; past the
/// last, unlimited.
pub const ALLOWANCE_STEPS: [i32; 8] = [0, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000, 500_000];

/// One row of the lance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanceRow {
    pub row: RosterRow,
    /// A player's key (the page's ASSIGN and allowance act on it); `None`
    /// for the commander and the career's AI crew.
    pub key: Option<PlayerKey>,
    /// A player's allowance this contract; `None` for others.
    pub allowance: Option<Allowance>,
    pub spent: i32,
    /// What the commander should know of a player who has no Mech.
    pub note: Option<&'static str>,
}

/// Under a player who flies the loan, no Mech standing free (ADR 0332).
pub const LOAN_NOTE: &str = "You have no Mech for this player: a hovercraft is lent for the mission. Losing it costs nothing.";
/// Under a player who flies the loan while a Mech stands free in the bay.
pub const FREE_MECH_NOTE: &str = "A Mech stands free in your bay. Assign it, or this player flies the hovercraft lent for the mission.";

/// What a player's page of the lobby says once the commander has called a
/// mission off (ADR 0327).
pub const CALLED_OFF: &str = "The commander called the mission off. Nothing of it was recorded, and it can be flown again: mark READY for it.";

/// A roster row's Mech as every page writes it.
#[must_use]
pub fn mech_words(row: &RosterRow) -> String {
    match &row.mech {
        Some((_, name)) if row.loan => format!("{name} (on loan)"),
        Some((_, name)) => name.clone(),
        None => "no Mech".to_owned(),
    }
}

/// A player's request for another Mech.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRow {
    pub key: PlayerKey,
    pub name: String,
    pub mech: Identity,
    pub designation: String,
}

/// **The commander's page.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommanderPage {
    /// Where the lobby listens, for the commander to tell his players.
    pub address: SocketAddr,
    pub waiting: Vec<Admission>,
    pub lance: Vec<LanceRow>,
    pub requests: Vec<RequestRow>,
    pub bay: Vec<BayRow>,
    pub chat: Vec<(String, String)>,
    /// The contract chosen, by its scenario's name.
    pub contract: Option<String>,
    pub in_flight: bool,
    /// Every connected player has marked ready (informs; never holds).
    pub all_ready: bool,
    /// The company's aerotech pilot stays behind in co-op (`RULE` 149): the
    /// line that says so, where it has one.
    pub aerotech: Option<&'static str>,
}

/// What the page says of the company's aerotech pilot.
pub const AEROTECH_STAYS: &str = "Your aerotech flies in single player only so far: he stays behind, and his salary is not charged.";

pub(crate) fn commander_page(lobby: &CoopLobby, shell: &Shell) -> CommanderPage {
    let Some(career) = &shell.career else {
        return CommanderPage {
            address: lobby.local_addr(),
            waiting: lobby.admissions().cloned().collect(),
            lance: Vec::new(),
            requests: Vec::new(),
            bay: Vec::new(),
            chat: lobby.chat().to_vec(),
            contract: None,
            in_flight: lobby.mission().is_some(),
            all_ready: lobby.all_ready(),
            aerotech: shell.aerotech_stays_in_coop().then_some(AEROTECH_STAYS),
        };
    };
    let loan_note = if mercs_campaign::coop::a_mech_stands_free(career) {
        FREE_MECH_NOTE
    } else {
        LOAN_NOTE
    };
    let lance = lobby
        .roster(career, shell)
        .into_iter()
        .map(|row| {
            let joiner = career.coop.by_crew(row.crew);
            LanceRow {
                note: row.loan.then_some(loan_note),
                key: joiner.map(|j| j.key),
                allowance: joiner.map(|j| j.allowance),
                spent: joiner.map_or(0, |j| j.spent),
                row,
            }
        })
        .collect();
    let name_of = |key: &PlayerKey| {
        career
            .coop
            .by_key(key)
            .and_then(|j| career.crew.iter().find(|p| p.identity == Some(j.crew)))
            .map(|p| p.name.clone())
            .unwrap_or_default()
    };
    let requests = lobby
        .requests()
        .iter()
        .map(|r| RequestRow {
            key: r.key,
            name: name_of(&r.key),
            mech: r.mech,
            designation: career
                .hangar
                .iter()
                .find(|m| m.identity == Some(r.mech))
                .map(|m| crate::lobby::mech_name(career, m))
                .unwrap_or_default(),
        })
        .collect();
    CommanderPage {
        address: lobby.local_addr(),
        waiting: lobby.admissions().cloned().collect(),
        lance,
        requests,
        bay: bay_rows(career),
        chat: lobby.chat().to_vec(),
        contract: shell.contract.as_ref().map(|c| c.scenario.clone()),
        in_flight: lobby.mission().is_some(),
        all_ready: lobby.all_ready(),
        aerotech: shell.aerotech_stays_in_coop().then_some(AEROTECH_STAYS),
    }
}

/// **The allowance one step up or down** the page's steps: an amount
/// between two steps goes to the nearer step in that direction; up past the
/// last is unlimited, down from unlimited the last step.
#[must_use]
pub fn step_allowance(allowance: Allowance, up: bool) -> Allowance {
    let last = ALLOWANCE_STEPS[ALLOWANCE_STEPS.len() - 1];
    match (allowance, up) {
        (Allowance::Unlimited, true) => Allowance::Unlimited,
        (Allowance::Unlimited, false) => Allowance::Limit(last),
        (Allowance::Limit(at), true) => ALLOWANCE_STEPS
            .iter()
            .copied()
            .find(|&s| s > at)
            .map_or(Allowance::Unlimited, Allowance::Limit),
        (Allowance::Limit(at), false) => Allowance::Limit(
            ALLOWANCE_STEPS
                .iter()
                .rev()
                .copied()
                .find(|&s| s < at)
                .unwrap_or(0),
        ),
    }
}

/// An amount of C-bills as the page writes it: `25,000`.
#[must_use]
pub fn c_bills(amount: i32) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    if amount < 0 {
        out.insert(0, '-');
    }
    out
}

/// An allowance as the page writes it.
#[must_use]
pub fn allowance_text(allowance: Allowance) -> String {
    match allowance {
        Allowance::Limit(limit) => c_bills(limit),
        Allowance::Unlimited => "Unlimited".to_owned(),
    }
}

/// A chat line cut to what the wire carries, on a character's boundary.
#[must_use]
pub fn clip_chat(text: &str) -> String {
    let mut end = text.len().min(MAX_CHAT_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_allowance_steps_up_to_unlimited_and_back() {
        let mut a = Allowance::Limit(0);
        let mut seen = vec![a];
        for _ in 0..ALLOWANCE_STEPS.len() + 2 {
            a = step_allowance(a, true);
            seen.push(a);
        }
        assert_eq!(seen[1], Allowance::Limit(5_000));
        assert_eq!(seen[ALLOWANCE_STEPS.len()], Allowance::Unlimited);
        assert_eq!(*seen.last().unwrap(), Allowance::Unlimited);
        assert_eq!(
            step_allowance(Allowance::Unlimited, false),
            Allowance::Limit(500_000)
        );
        assert_eq!(
            step_allowance(Allowance::Limit(0), false),
            Allowance::Limit(0)
        );
        // Between two steps: to the nearer step in that direction.
        assert_eq!(
            step_allowance(Allowance::Limit(12_000), true),
            Allowance::Limit(25_000)
        );
        assert_eq!(
            step_allowance(Allowance::Limit(12_000), false),
            Allowance::Limit(10_000)
        );
    }

    #[test]
    fn amounts_are_written_with_thousands() {
        assert_eq!(c_bills(0), "0");
        assert_eq!(c_bills(999), "999");
        assert_eq!(c_bills(25_000), "25,000");
        assert_eq!(c_bills(1_250_000), "1,250,000");
        assert_eq!(c_bills(-4_500), "-4,500");
        assert_eq!(allowance_text(Allowance::Unlimited), "Unlimited");
    }

    #[test]
    fn a_chat_line_is_cut_on_a_character() {
        let long = "é".repeat(150);
        let cut = clip_chat(&long);
        assert!(cut.len() <= MAX_CHAT_BYTES);
        assert_eq!(cut.chars().count(), MAX_CHAT_BYTES / 2);
        assert_eq!(clip_chat("form on me"), "form on me");
    }
}
