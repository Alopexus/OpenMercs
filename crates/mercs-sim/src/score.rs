//! **A net game's score** (phase 2, the census's 3.2; `docs/behavior/netmech.md`,
//! *The score*): the kill matrix, each player's score, the HUD's kills line
//! and the leader. Single player keeps none of it: the runtime writes it only
//! in a net game (`World::multiplayer`), and its own tally is
//! `confirmed_kills`, the career's.
//!
//! **A player** is a seat that scores: every pilot, in slot order, then every
//! bot (phase 2's D11), so player `p` is pilot `p` and player `pilots + b` is
//! bot `b`. The original's matrix is eight by eight; this one is sixteen by
//! sixteen under both presets (ADR 0133, the owner's sixteen pilots), so
//! every seat a match can hold scores, and a match of more players than that
//! counts the first sixteen. The first eight's cells are the original's.
//!
//! - **The matrix**, killer by victim (`0x101FD732`), is added to when a
//!   player's Mech dies to a player (`0x10035FAB`); a suicide counts on the
//!   diagonal, and a death with no attacker, or to anything that is not a
//!   player, counts nothing.
//! - **A player's score** (`0x10021F74`) is one for each kill of a player in
//!   another group, less one for each kill in his own group, team kills and
//!   suicides alike.
//! - **The HUD's kills line** (`[0x100AD338]`, network games only) is the
//!   killer's own count, kept in the destruction routine `0x10035EF6`: +1
//!   for a victim hostile to him, -1 for one of his own group, whatever the
//!   victim is.
//! - **The leader** (`0x100410DC`, `[0x101FD7B2]`): in free for all, the
//!   player with the best score, none on a tie (the original's `-2`); in a
//!   team game none is named.

/// **The most players the matrix counts**: sixteen, the most a match seats
/// (`mercs_net`'s `MAX_PLAYERS`), under both presets (ADR 0133). The
/// original's is eight; the score is not saved, recorded or folded into a
/// fingerprint, and single player keeps none, so the widening moves nothing
/// a recording or a save holds.
pub const PLAYERS: usize = 16;

/// **The leader by the score** (`0x100410DC`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leader {
    /// The player with the best score.
    Player(usize),
    /// Two or more share the best score (the original's `-2`).
    Tie,
}

/// **The match's score**: the kill matrix and each player's kills line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Score {
    /// Kills by killer (row) and victim (column), `0x101FD732`.
    pub matrix: [[u16; PLAYERS]; PLAYERS],
    /// Each player's HUD kills line, `[0x100AD338]` on his own machine.
    pub kills_line: [i32; PLAYERS],
}

impl Score {
    /// **A player's Mech died to a player** (`0x10035FAB`): the matrix's
    /// cell, killer by victim. A player past the sixteenth counts nothing.
    pub fn record_kill(&mut self, killer: usize, victim: usize) {
        if let Some(cell) = self
            .matrix
            .get_mut(killer)
            .and_then(|row| row.get_mut(victim))
        {
            *cell = cell.saturating_add(1);
        }
    }

    /// **The killer's kills line** (`0x10035EF6`): `+1` for a victim hostile
    /// to him, `-1` for one of his own group, nothing for anything else.
    pub fn count_on_line(&mut self, killer: usize, hostile: bool, own_group: bool) {
        let Some(line) = self.kills_line.get_mut(killer) else {
            return;
        };
        if hostile {
            *line += 1;
        } else if own_group {
            *line -= 1;
        }
    }

    /// **Every player's score** (`0x10021F74`), by each player's group
    /// (`groups[player]`; the original's actor `+8`): `+1` for each kill of
    /// a player in another group, `-1` for each in his own, his own deaths
    /// by his own hand among them.
    #[must_use]
    pub fn scores(&self, groups: &[u8]) -> Vec<i32> {
        let players = groups.len().min(PLAYERS);
        (0..players)
            .map(|killer| {
                (0..players)
                    .map(|victim| {
                        let kills = i32::from(self.matrix[killer][victim]);
                        if groups[killer] == groups[victim] {
                            -kills
                        } else {
                            kills
                        }
                    })
                    .sum()
            })
            .collect()
    }

    /// **The leader** (`0x100410DC`): in free for all, the best of `scores`,
    /// [`Leader::Tie`] when two share it; `None` in a team game or with no
    /// player.
    #[must_use]
    pub fn leader(scores: &[i32], team_game: bool) -> Option<Leader> {
        if team_game {
            return None;
        }
        let best = *scores.iter().max()?;
        let mut leaders = scores.iter().enumerate().filter(|(_, s)| **s == best);
        let (first, _) = leaders.next()?;
        Some(if leaders.next().is_some() {
            Leader::Tie
        } else {
            Leader::Player(first)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_is_kills_of_other_groups_less_kills_in_ones_own() {
        let mut score = Score::default();
        // Groups: players 0 and 1 together, 2 and 3 apart.
        let groups = [0, 0, 1, 2];
        score.record_kill(0, 2);
        score.record_kill(0, 3);
        score.record_kill(0, 1); // a team kill
        score.record_kill(2, 2); // a suicide
        score.record_kill(3, 0);
        score.record_kill(9, 0); // the ninth scores (ADR 0133)
        score.record_kill(PLAYERS, 0); // past the sixteenth: nothing
        score.record_kill(0, PLAYERS);
        assert_eq!(score.scores(&groups), [1, 0, -1, 1]);
        assert_eq!(score.matrix[9][0], 1, "the ninth player's kill is kept");
        let sixteen: Vec<u8> = (0..16).collect();
        assert_eq!(score.scores(&sixteen)[9], 1, "and scored");
        assert_eq!(
            score
                .matrix
                .iter()
                .flatten()
                .map(|c| u32::from(*c))
                .sum::<u32>(),
            6,
            "nothing past the sixteenth"
        );
        assert_eq!(score.matrix[2][2], 1, "the suicide on the diagonal");
        assert_eq!(
            Score::leader(&score.scores(&groups), false),
            Some(Leader::Tie)
        );
        assert_eq!(Score::leader(&[0, 3, 1], false), Some(Leader::Player(1)));
        assert_eq!(Score::leader(&[0, 3, 1], true), None, "a team game");
        assert_eq!(Score::leader(&[], false), None);
    }

    #[test]
    fn the_kills_line_counts_hostiles_up_and_its_own_group_down() {
        let mut score = Score::default();
        score.count_on_line(1, true, false);
        score.count_on_line(1, true, false);
        score.count_on_line(1, false, true);
        score.count_on_line(1, false, false);
        score.count_on_line(12, true, false);
        score.count_on_line(PLAYERS, true, false);
        assert_eq!(score.kills_line[1], 1);
        assert_eq!(score.kills_line[12], 1, "the thirteenth's line counts");
        assert_eq!(score.kills_line.iter().sum::<i32>(), 2);
    }
}
