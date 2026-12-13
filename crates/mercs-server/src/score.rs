//! **The server's tally of the match's score** (the multiplayer gaps'
//! group 1, "Who won"; ADR 0116): what the clients are sent as
//! [`ServerReliable::Scores`](mercs_net::msg::ServerReliable::Scores) and
//! what the console says of each kill and each change of score.
//!
//! It reads only the simulation's own tally ([`Tally`], from
//! `WorldView::tally`): the kill matrix, each player's kills line and the
//! players' groups (`mercs_sim::score`). Nothing here scores; it names.
//!
//! - **The board** lists every pilot slot (pilot `p` is wire slot `p`, the
//!   host's rule) among the matrix's sixteen that has had a client or has a
//!   score or a kills line other than nought, with the name its client last
//!   gave (kept after a leave; empty for a seat never flown). The **leader**
//!   is the sim's rule (`Score::leader`: the best score, a tie when shared,
//!   none in a team game) over the board's lines, not over seats nobody
//!   flies.
//! - **A leaver's entry closed** (ADR 0127): when his slot's rejoin grace
//!   runs out, his line is closed as it stands and kept on the board for
//!   the match's report ([`Presence::Left`], after the live lines; at most
//!   [`CLOSED_KEPT`], sixteen, the oldest dropped past them), and the
//!   slot's live line starts again from nought: the next pilot to take the
//!   slot is scored from the tally's figures at the closing (the slot's
//!   base), not from the leaver's. The simulation's matrix is not touched;
//!   the leader is the sim's rule over every listed line, closed ones too
//!   (in the original a leaver's row stood to the end).
//! - **Every pilot of the sixteen scores** (ADR 0133, both presets): the
//!   original's matrix is eight by eight, the simulation's sixteen by
//!   sixteen (`mercs_sim::score::PLAYERS`), as many as a match seats.
//! - **The console's kill lines** come from the matrix's rises (a player
//!   killed by a player: a kill, a team kill or a Mech destroyed by its own
//!   pilot) and from a kills line's move that no rise explains (something
//!   not a player destroyed, by wire id where `killed_by` names it).

use mercs_net::msg::{MAX_SCORE_LINES, Presence, ScoreBoard, ScoreLeader, ScoreLine, Slot};
use mercs_sim::score::{Leader, PLAYERS, Score};

use crate::world_view::Tally;

/// The server's tally: the names, the last tally read and the last board.
#[derive(Debug, Clone)]
pub struct Scorer {
    /// Each pilot slot's name, as its client last gave it; `None` for a
    /// slot never flown.
    names: Vec<Option<String>>,
    /// Whether each pilot slot's client is in the match.
    presence: Vec<Presence>,
    /// Each pilot slot's base: the score and kills line its closed entries
    /// took with them, which its live line does not count.
    base: Vec<(i32, i32)>,
    /// **The closed entries** of pilots who left early, oldest first, at
    /// most [`CLOSED_KEPT`].
    closed: Vec<ScoreLine>,
    last: Tally,
    board: ScoreBoard,
}

/// **The closed entries kept**: the board carries [`MAX_SCORE_LINES`]
/// lines, at most the matrix's sixteen of them live (ADR 0133).
pub const CLOSED_KEPT: usize = MAX_SCORE_LINES - PLAYERS;

/// What one look at the tally found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Update {
    /// The console's lines: each kill, then the scores if they moved.
    pub lines: Vec<String>,
    /// The board changed: send it.
    pub changed: bool,
}

impl Scorer {
    /// A tally for `pilot_slots` pilots (at most the matrix's sixteen score).
    #[must_use]
    pub fn new(pilot_slots: usize) -> Self {
        Self {
            names: vec![None; pilot_slots.min(PLAYERS)],
            presence: vec![Presence::Gone; pilot_slots.min(PLAYERS)],
            base: vec![(0, 0); pilot_slots.min(PLAYERS)],
            closed: Vec::new(),
            last: Tally::default(),
            board: ScoreBoard::default(),
        }
    }

    /// **A tally for `pilot_slots` pilots and `bots` AI bots** (ADR 0269):
    /// the bots are the simulation's players after the pilots (player
    /// `pilot_slots + b` is bot `b`, `mercs_sim::score`), so each takes the
    /// line of that slot, named [`crate::bot_name`] and in the match from
    /// the start, its kills and deaths on the board and the console as a
    /// pilot's. No client ever takes a bot's slot (the host seats a joiner
    /// in a pilot slot alone). With no bot, [`Self::new`].
    #[must_use]
    pub fn with_bots(pilot_slots: usize, bots: usize) -> Self {
        let mut scorer = Self::new(pilot_slots);
        let seats = (pilot_slots + bots).min(PLAYERS);
        for b in 0..seats.saturating_sub(scorer.names.len()) {
            scorer.names.push(Some(crate::bot_name(b)));
            scorer.presence.push(Presence::Here);
            scorer.base.push((0, 0));
        }
        if bots > 0 {
            scorer.rebuild();
        }
        scorer
    }

    /// The board as last built.
    #[must_use]
    pub fn board(&self) -> &ScoreBoard {
        &self.board
    }

    /// **A client took pilot slot `slot`** under `name`. Whether the board
    /// changed (a new line or a new name): if not, only the joiner needs it.
    pub fn joined(&mut self, slot: usize, name: &str) -> bool {
        let Some(entry) = self.names.get_mut(slot) else {
            return false;
        };
        *entry = Some(name.to_owned());
        self.presence[slot] = Presence::Here;
        self.rebuild()
    }

    /// **Pilot slot `slot`'s client silent, heard again or gone**
    /// ([`Presence`]). Whether the board changed.
    pub fn set_presence(&mut self, slot: usize, presence: Presence) -> bool {
        let Some(entry) = self.presence.get_mut(slot) else {
            return false;
        };
        *entry = presence;
        self.rebuild()
    }

    /// **Close pilot slot `slot`'s entry** (ADR 0127: his rejoin grace ran
    /// out): his line, if he had one, is kept as it stands, marked
    /// [`Presence::Left`], and the slot's live line starts again from
    /// nought with no name. Whether the board changed.
    pub fn close(&mut self, slot: usize) -> bool {
        if slot >= self.names.len() {
            return false;
        }
        let raw = self.raw(slot);
        let (score, kills) = (raw.0 - self.base[slot].0, raw.1 - self.base[slot].1);
        if let Some(name) = self.names[slot].take()
            && let Ok(wire) = Slot::try_from(slot)
        {
            self.closed.push(ScoreLine {
                slot: wire,
                name,
                score,
                kills,
                presence: Presence::Left,
            });
            if self.closed.len() > CLOSED_KEPT {
                self.closed.remove(0);
            }
        }
        self.base[slot] = raw;
        self.presence[slot] = Presence::Gone;
        self.rebuild()
    }

    /// **The match's end closes every leaver's entry** (ADR 0127, the
    /// owner's flight of 2026-11-03): a pilot slot whose pilot left and is
    /// not back (gone with his name kept: inside his rejoin grace, or gone
    /// once the end was latched) left early, so its line is closed as
    /// [`Self::close`] closes it and the end's board says so. The slots
    /// closed, in order.
    pub fn close_leavers(&mut self) -> Vec<usize> {
        let leavers: Vec<usize> = (0..self.names.len())
            .filter(|&p| self.presence[p] == Presence::Gone && self.names[p].is_some())
            .collect();
        for &p in &leavers {
            self.close(p);
        }
        leavers
    }

    /// Pilot slot `p`'s figures on the tally, its base not taken off.
    fn raw(&self, p: usize) -> (i32, i32) {
        let groups = &self.last.groups;
        let score = if p < groups.len().min(PLAYERS) {
            self.last.score.scores(groups)[p]
        } else {
            0
        };
        (score, self.last.score.kills_line[p])
    }

    /// **The tally after a step**: the console's lines for what moved, and
    /// whether the board changed.
    pub fn update(&mut self, tally: &Tally, tick: u32) -> Update {
        if *tally == self.last {
            return Update::default();
        }
        let mut lines = self.kill_lines(tally, tick);
        let before = self.board.clone();
        self.last = tally.clone();
        let changed = self.rebuild();
        if changed && score_moved(&before, &self.board) {
            lines.push(format!("server: scores: {}", self.summary()));
        }
        Update { lines, changed }
    }

    /// **The final scores' line**, for the match's end.
    #[must_use]
    pub fn final_line(&self) -> String {
        let result = match self.board.leader {
            Some(ScoreLeader::Player(_) | ScoreLeader::Left(_)) => {
                self.board.leader_line().map_or_else(String::new, |l| {
                    format!("; winner {} ({})", display(l), l.score)
                })
            }
            Some(ScoreLeader::Tie) => {
                let best = self
                    .board
                    .players
                    .iter()
                    .map(|l| l.score)
                    .max()
                    .unwrap_or(0);
                let names: Vec<String> = self
                    .board
                    .players
                    .iter()
                    .filter(|l| l.score == best)
                    .map(display)
                    .collect();
                format!("; a tie at {best}: {}", names.join(", "))
            }
            None if self.last.team_game => "; a team game names no winner".to_owned(),
            None => String::new(),
        };
        format!("server: final scores: {}{result}", self.scores_text())
    }

    fn scores_text(&self) -> String {
        if self.board.players.is_empty() {
            return "nobody played".to_owned();
        }
        self.board
            .players
            .iter()
            .map(|l| format!("{} {}", display(l), l.score))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn summary(&self) -> String {
        let leader = match self.board.leader {
            Some(ScoreLeader::Player(_) | ScoreLeader::Left(_)) => self
                .board
                .leader_line()
                .map_or_else(String::new, |l| format!("; leader {}", display(l))),
            Some(ScoreLeader::Tie) => "; a tie".to_owned(),
            None => String::new(),
        };
        format!("{}{leader}", self.scores_text())
    }

    /// The board from the names and the last tally; whether it changed.
    fn rebuild(&mut self) -> bool {
        let score = &self.last.score;
        let groups = &self.last.groups;
        let scores = if groups.is_empty() {
            Vec::new()
        } else {
            score.scores(groups)
        };
        let mut players: Vec<ScoreLine> = (0..self.names.len())
            .filter_map(|p| {
                let score_of = scores.get(p).copied().unwrap_or(0) - self.base[p].0;
                let kills = score.kills_line[p] - self.base[p].1;
                let name = self.names[p].clone();
                (name.is_some() || score_of != 0 || kills != 0).then(|| ScoreLine {
                    slot: p as Slot,
                    name: name.unwrap_or_default(),
                    score: score_of,
                    kills,
                    presence: self.presence[p],
                })
            })
            .collect();
        players.extend(self.closed.iter().cloned());
        let listed: Vec<i32> = players.iter().map(|l| l.score).collect();
        let leader = Score::leader(&listed, self.last.team_game).map(|leader| match leader {
            Leader::Player(i) if players[i].presence == Presence::Left => {
                ScoreLeader::Left(u8::try_from(i).unwrap_or(u8::MAX))
            }
            Leader::Player(i) => ScoreLeader::Player(players[i].slot),
            Leader::Tie => ScoreLeader::Tie,
        });
        let board = ScoreBoard { players, leader };
        let changed = board != self.board;
        self.board = board;
        changed
    }

    /// Who is pilot `p` on the console.
    fn who(&self, p: usize) -> String {
        match self.names.get(p).and_then(Option::as_ref) {
            Some(name) if !name.is_empty() => format!("{name} (slot {p})"),
            _ => format!("slot {p}"),
        }
    }

    /// Each kill since the last tally.
    fn kill_lines(&self, tally: &Tally, tick: u32) -> Vec<String> {
        let mut lines = Vec::new();
        let players = self.names.len().min(tally.groups.len());
        let group = |p: usize| tally.groups.get(p).copied();
        for killer in 0..players {
            // What the matrix's rises account for on the killer's line.
            let mut explained = 0i32;
            for victim in 0..players {
                let was = self.last.score.matrix[killer][victim];
                let is = tally.score.matrix[killer][victim];
                for _ in was..is {
                    let own = group(killer) == group(victim);
                    explained += if own { -1 } else { 1 };
                    lines.push(if killer == victim {
                        format!(
                            "server: kill: {} destroyed their own Mech at tick {tick}",
                            self.who(killer)
                        )
                    } else {
                        format!(
                            "server: kill: {} killed {}{} at tick {tick}",
                            self.who(killer),
                            if own { "their teammate " } else { "" },
                            self.who(victim)
                        )
                    });
                }
            }
            let moved = tally.score.kills_line[killer] - self.last.score.kills_line[killer];
            let rest = moved - explained;
            if rest == 0 {
                continue;
            }
            // The new deaths his shots caused that are not pilots' Mechs.
            let source = tally.sources.get(killer).copied();
            let victims: Vec<String> = tally
                .killed_by
                .iter()
                .filter(|(victim, by)| {
                    by.is_some()
                        && *by == source
                        && !tally.sources.contains(victim)
                        && !self.last.killed_by.iter().any(|(v, _)| v == victim)
                })
                .map(|(victim, _)| format!("actor {victim}"))
                .collect();
            let what = if victims.is_empty() {
                "something not a player".to_owned()
            } else {
                victims.join(", ")
            };
            lines.push(format!(
                "server: kill: {} destroyed {what} ({}{} on their kills line) at tick {tick}",
                self.who(killer),
                if rest > 0 { "+" } else { "" },
                rest
            ));
        }
        lines
    }
}

/// A line's name on the console: its name, or its slot; a closed entry's
/// says he left early.
fn display(line: &ScoreLine) -> String {
    let name = if line.name.is_empty() {
        format!("slot {}", line.slot)
    } else {
        line.name.clone()
    };
    if line.presence == Presence::Left {
        format!("{name} (left early)")
    } else {
        name
    }
}

/// Whether any score differs (not a name, not a kills line alone).
fn score_moved(before: &ScoreBoard, after: &ScoreBoard) -> bool {
    let figures = |b: &ScoreBoard| -> Vec<(Slot, i32)> {
        b.players.iter().map(|l| (l.slot, l.score)).collect()
    };
    figures(before) != figures(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(groups: &[u8]) -> Tally {
        Tally {
            groups: groups.to_vec(),
            sources: (0..groups.len() as u32).map(|p| 100 + p).collect(),
            ..Tally::default()
        }
    }

    /// A kill of another group's pilot scores one, names both, and the
    /// board leads with the killer; idle seats stay off the board.
    #[test]
    fn a_kill_names_both_and_leads() {
        let mut s = Scorer::new(4);
        assert!(s.joined(0, "Ann"));
        assert!(s.joined(1, "Bob"));
        let mut t = tally(&[0, 1, 2, 3]);
        let first = s.update(&t, 10);
        assert!(first.lines.is_empty());
        assert_eq!(s.board().players.len(), 2);
        assert_eq!(s.board().leader, Some(ScoreLeader::Tie));
        t.score.record_kill(0, 1);
        t.score.count_on_line(0, true, false);
        t.killed_by.push((101, Some(100)));
        let u = s.update(&t, 20);
        assert!(u.changed);
        assert_eq!(
            u.lines,
            vec![
                "server: kill: Ann (slot 0) killed Bob (slot 1) at tick 20".to_owned(),
                "server: scores: Ann 1, Bob 0; leader Ann".to_owned(),
            ]
        );
        let ann = s.board().line(0).unwrap();
        assert_eq!((ann.score, ann.kills), (1, 1));
        assert_eq!(s.board().leader, Some(ScoreLeader::Player(0)));
        assert_eq!(
            s.final_line(),
            "server: final scores: Ann 1, Bob 0; winner Ann (1)"
        );
        // The same tally again moves nothing.
        assert_eq!(s.update(&t, 21), Update::default());
    }

    /// A pilot destroying his own Mech loses one; a team kill loses one and
    /// says so; a team game names no leader.
    #[test]
    fn a_suicide_and_a_team_kill_cost_one() {
        let mut s = Scorer::new(3);
        for (p, n) in ["Ann", "Bob", "Cid"].iter().enumerate() {
            s.joined(p, n);
        }
        let mut t = tally(&[0, 0, 1]);
        t.team_game = true;
        t.score.record_kill(0, 0);
        t.score.count_on_line(0, false, true);
        t.score.record_kill(1, 0);
        t.score.count_on_line(1, false, true);
        let u = s.update(&t, 5);
        assert_eq!(
            u.lines[..2],
            [
                "server: kill: Ann (slot 0) destroyed their own Mech at tick 5".to_owned(),
                "server: kill: Bob (slot 1) killed their teammate Ann (slot 0) at tick 5"
                    .to_owned(),
            ]
        );
        assert_eq!(s.board().line(0).unwrap().score, -1);
        assert_eq!(s.board().line(1).unwrap().score, -1);
        assert_eq!(s.board().leader, None);
        assert!(s.final_line().ends_with("; a team game names no winner"));
    }

    /// A kills line's move with no player killed names the actor
    /// `killed_by` credits to him, and changes no score.
    #[test]
    fn a_non_player_kill_moves_only_the_kills_line() {
        let mut s = Scorer::new(2);
        s.joined(0, "Ann");
        let mut t = tally(&[0, 1]);
        s.update(&t, 1);
        t.score.count_on_line(0, true, false);
        t.killed_by.push((7, Some(100)));
        let u = s.update(&t, 9);
        assert_eq!(
            u.lines,
            vec![
                "server: kill: Ann (slot 0) destroyed actor 7 (+1 on their kills line) at tick 9"
                    .to_owned()
            ]
        );
        assert!(u.changed);
        let ann = s.board().line(0).unwrap();
        assert_eq!((ann.score, ann.kills), (0, 1));
    }

    /// **A leaver's entry closed** (ADR 0127): his line kept as it stood,
    /// marked as left early, and leading if it is the best; the slot's
    /// next pilot starts from nought however the matrix's row stands, and
    /// his kills count from there.
    #[test]
    fn a_closed_entry_is_kept_and_the_next_pilot_starts_afresh() {
        let mut s = Scorer::new(3);
        s.joined(0, "Ann");
        s.joined(1, "Bob");
        let mut t = tally(&[0, 1, 2]);
        t.score.record_kill(0, 1);
        t.score.record_kill(0, 1);
        t.score.count_on_line(0, true, false);
        t.score.count_on_line(0, true, false);
        s.update(&t, 10);
        s.set_presence(0, Presence::Gone);
        assert!(s.close(0));
        let board = s.board().clone();
        assert_eq!(board.players.len(), 2, "{board:?}");
        assert!(board.line(0).is_none(), "the slot has no live line");
        let ann = &board.players[1];
        assert_eq!(
            (
                ann.slot,
                ann.name.as_str(),
                ann.score,
                ann.kills,
                ann.presence
            ),
            (0, "Ann", 2, 2, Presence::Left)
        );
        assert_eq!(board.leader, Some(ScoreLeader::Left(1)));
        assert_eq!(
            s.final_line(),
            "server: final scores: Bob 0, Ann (left early) 2; winner Ann (left early) (2)"
        );
        // Cid takes slot 0 and kills Bob once: one, not three.
        assert!(s.joined(0, "Cid"));
        t.score.record_kill(0, 1);
        t.score.count_on_line(0, true, false);
        let u = s.update(&t, 20);
        assert_eq!(
            u.lines[0],
            "server: kill: Cid (slot 0) killed Bob (slot 1) at tick 20"
        );
        let cid = s.board().line(0).unwrap();
        assert_eq!((cid.name.as_str(), cid.score, cid.kills), ("Cid", 1, 1));
        assert_eq!(s.board().players.len(), 3);
        assert_eq!(s.board().leader, Some(ScoreLeader::Left(2)));
        // A slot closed with nobody's entry in it keeps nothing.
        assert!(!s.close(2));
        assert_eq!(s.board().players.len(), 3);
    }

    /// **The end closes a leaver still in his grace** (the owner's flight
    /// of 2026-11-03: `end` typed inside Bot1's 60 s grace read "Bot1",
    /// not "Bot1 (left early)"): a gone pilot with his name is closed, a
    /// pilot here or silent is not, nor a slot never flown, nor a closed
    /// slot again.
    #[test]
    fn the_end_closes_a_leaver_inside_his_grace() {
        let mut s = Scorer::new(5);
        s.joined(0, "Pilot");
        s.joined(1, "Bot1");
        s.joined(2, "Bot2");
        s.joined(3, "Bot3");
        let mut t = tally(&[0, 1, 2, 3, 4]);
        t.score.record_kill(1, 2);
        t.score.count_on_line(1, true, false);
        s.update(&t, 10);
        s.set_presence(1, Presence::Gone);
        s.set_presence(3, Presence::Silent);
        assert_eq!(
            s.final_line(),
            "server: final scores: Pilot 0, Bot1 1, Bot2 0, Bot3 0; winner Bot1 (1)",
            "the flight's board: he is only gone"
        );
        assert_eq!(s.close_leavers(), vec![1]);
        let board = s.board().clone();
        assert!(board.line(1).is_none(), "{board:?}");
        let bot1 = board.players.last().unwrap();
        assert_eq!(
            (bot1.slot, bot1.name.as_str(), bot1.score, bot1.presence),
            (1, "Bot1", 1, Presence::Left)
        );
        assert_eq!(board.leader, Some(ScoreLeader::Left(3)));
        assert_eq!(
            s.final_line(),
            "server: final scores: Pilot 0, Bot2 0, Bot3 0, Bot1 (left early) 1; \
             winner Bot1 (left early) (1)"
        );
        assert!(s.close_leavers().is_empty(), "closed once");
        assert_eq!(s.board(), &board);
    }

    /// A tie is named with every player sharing the top; a name is kept
    /// after its pilot leaves (the board does not drop him); a seat past
    /// the matrix's sixteen is never listed.
    #[test]
    fn a_tie_and_seats_past_sixteen() {
        let mut s = Scorer::new(18);
        assert!(!s.joined(16, "Late"));
        s.joined(0, "Ann");
        s.joined(1, "Bob");
        let mut t = tally(&[0, 1, 2]);
        t.score.record_kill(0, 2);
        t.score.record_kill(1, 2);
        s.update(&t, 3);
        assert_eq!(s.board().leader, Some(ScoreLeader::Tie));
        // Slot 2, killed but never flown and scoring nothing, is not listed.
        assert_eq!(s.board().players.len(), 2);
        assert_eq!(
            s.final_line(),
            "server: final scores: Ann 1, Bob 1; a tie at 1: Ann, Bob"
        );
    }

    /// **Sixteen pilots** (ADR 0133): a kill by slot 9 of slot 15 is
    /// scored, named on the console, on the board and in the final line;
    /// sixteen leavers' closed entries are kept beside sixteen live lines,
    /// and the board crosses the wire whole.
    #[test]
    fn the_ninth_and_later_pilots_score() {
        let groups: Vec<u8> = (0..16).collect();
        let mut s = Scorer::new(16);
        for p in 0..16 {
            s.joined(p, &format!("P{p}"));
        }
        let mut t = tally(&groups);
        t.score.record_kill(9, 15);
        t.score.count_on_line(9, true, false);
        let update = s.update(&t, 40);
        assert_eq!(
            update.lines[0],
            "server: kill: P9 (slot 9) killed P15 (slot 15) at tick 40"
        );
        let line = s.board().line(9).expect("slot 9's line");
        assert_eq!((line.score, line.kills), (1, 1));
        assert_eq!(s.board().leader, Some(ScoreLeader::Player(9)));
        assert!(
            s.final_line().ends_with("; winner P9 (1)"),
            "{}",
            s.final_line()
        );
        // Every slot leaves and is taken again: sixteen closed, sixteen live.
        for p in 0..16 {
            s.close(p);
            s.joined(p, &format!("Q{p}"));
        }
        assert_eq!(s.board().players.len(), MAX_SCORE_LINES);
        let sent = mercs_net::msg::ServerReliable::Scores(s.board().clone());
        assert_eq!(
            mercs_net::msg::ServerReliable::decode(&sent.encode()).unwrap(),
            sent
        );
    }
}
