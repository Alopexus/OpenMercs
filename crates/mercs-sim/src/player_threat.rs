//! **Which pilot an AI actor calls the player in a net game** (phase 2's D2,
//! the owner's rule of 2026-11-01; ADR 0113 section 3).
//!
//! The AI's `PlayerActor` selector (`0x2200`) names one actor. In the
//! original each machine's AI named its own local player, so a net game run
//! on one server has no faithful answer to keep, and this is a departure
//! under both presets, reached only in a net game (`World::multiplayer`):
//!
//! - **The candidates** are the pilots (every actor marked the player) and
//!   the bots (D11's AI actors standing in pilot seats), never another AI
//!   Mech and never the asker itself.
//! - **The greater threat first**: of the candidates still alive, the one
//!   whose blows on the asker add up to the most damage over the last
//!   [`THREAT_WINDOW_TICKS`], the lower slot on a tie.
//! - **A choice is held** for [`THREAT_HOLD_TICKS`] before it may switch to
//!   another candidate; a held candidate who dies lets go at once.
//! - **The fallback**, with no candidate's blow in the window: the nearest
//!   live candidate, unheld, as before the rule.
//!
//! Single player keeps no record and names its one player.
//!
//! Everything here is in simulation ticks and kept in vectors in slot and
//! arrival order, so two runs of the same inputs choose the same.

/// **The window a blow counts in**: 10 s of simulation ticks (5,494 µs
/// each, `mercs_app::SIMULATION_STEP_MICROSECONDS`), 1,820 ticks.
pub const THREAT_WINDOW_TICKS: i32 = 1_820;

/// **How long a choice is held** before it may switch: 3 s, 546 ticks.
pub const THREAT_HOLD_TICKS: i32 = 546;

/// One blow a candidate landed on an asker.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Blow {
    tick: i32,
    by: u8,
    damage: f32,
}

/// A choice and the tick it was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    slot: u8,
    since: i32,
}

/// One asker's recent blows by candidates, and its held choice.
#[derive(Debug, Clone, PartialEq)]
struct Record {
    asker: u8,
    blows: Vec<Blow>,
    held: Option<Held>,
}

/// **Every AI actor's record of the candidates who hurt it**, by the
/// asker's world slot, and the bots' slots. Empty in single player.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerThreats {
    /// The bots' world slots: the candidates besides every actor marked the
    /// player. The runtime writes it before the AI runs each net game step.
    pub bots: Vec<u8>,
    /// Sorted by the asker's slot.
    records: Vec<Record>,
}

impl PlayerThreats {
    /// **Candidate `by` hurt `asker`** by `damage` at `tick`.
    pub fn record(&mut self, asker: u8, by: u8, damage: f32, tick: i32) {
        let blow = Blow { tick, by, damage };
        match self
            .records
            .binary_search_by_key(&asker, |record| record.asker)
        {
            Ok(at) => self.records[at].blows.push(blow),
            Err(at) => self.records.insert(
                at,
                Record {
                    asker,
                    blows: vec![blow],
                    held: None,
                },
            ),
        }
    }

    /// **Each asker's choice at `tick`**: the blows older than the window
    /// let go, then the greater live threat is chosen unless a live choice
    /// is still within its hold. `live` answers whether a candidate's slot
    /// still stands. An asker left with no blow and no choice is dropped.
    pub fn refresh(&mut self, tick: i32, live: impl Fn(u8) -> bool) {
        for record in &mut self.records {
            record
                .blows
                .retain(|blow| tick.wrapping_sub(blow.tick) < THREAT_WINDOW_TICKS);
            if let Some(held) = record.held
                && live(held.slot)
                && tick.wrapping_sub(held.since) < THREAT_HOLD_TICKS
            {
                continue;
            }
            // Totals by candidate in slot order, each summed in arrival
            // order; the strictly greater wins, so a tie keeps the lower slot.
            let mut totals: Vec<(u8, f32)> = Vec::new();
            for blow in &record.blows {
                match totals.binary_search_by_key(&blow.by, |(slot, _)| *slot) {
                    Ok(at) => totals[at].1 += blow.damage,
                    Err(at) => totals.insert(at, (blow.by, blow.damage)),
                }
            }
            let mut best: Option<(u8, f32)> = None;
            for (slot, total) in totals {
                if live(slot) && best.is_none_or(|(_, most)| total > most) {
                    best = Some((slot, total));
                }
            }
            record.held = match (best, record.held) {
                (Some((slot, _)), Some(held)) if held.slot == slot => Some(held),
                (Some((slot, _)), _) => Some(Held { slot, since: tick }),
                (None, _) => None,
            };
        }
        self.records
            .retain(|record| !record.blows.is_empty() || record.held.is_some());
    }

    /// **The tick of candidate `by`'s last blow on `asker`** still in the
    /// window, if any (`RULE` 136's hold, [`crate::bot_react`]).
    #[must_use]
    pub fn last_blow(&self, asker: u8, by: u8) -> Option<i32> {
        let at = self
            .records
            .binary_search_by_key(&asker, |record| record.asker)
            .ok()?;
        self.records[at]
            .blows
            .iter()
            .rev()
            .find(|blow| blow.by == by)
            .map(|blow| blow.tick)
    }

    /// The candidate `asker` holds as its greater threat, if any.
    #[must_use]
    pub fn held(&self, asker: u8) -> Option<u8> {
        let at = self
            .records
            .binary_search_by_key(&asker, |record| record.asker)
            .ok()?;
        self.records[at].held.map(|held| held.slot)
    }

    /// Whether no asker keeps a record.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule alone, on slots: the greater total wins and a tie goes to
    /// the lower slot; the hold keeps a choice against a greater threat for
    /// its 546 ticks and lets go at the 546th; a dead choice lets go at
    /// once; the window lets every blow go at 1,820 ticks and the record
    /// with it.
    #[test]
    fn the_greater_threat_is_held_and_the_window_lets_it_go() {
        let mut threats = PlayerThreats::default();
        threats.record(9, 4, 10.0, 0);
        threats.record(9, 2, 10.0, 0);
        threats.refresh(0, |_| true);
        assert_eq!(threats.held(9), Some(2), "a tie: the lower slot");

        threats.record(9, 4, 5.0, 1);
        threats.refresh(1, |_| true);
        assert_eq!(threats.held(9), Some(2), "slot 4 greater, but held");
        threats.refresh(THREAT_HOLD_TICKS - 1, |_| true);
        assert_eq!(threats.held(9), Some(2), "the hold's last tick");
        threats.refresh(THREAT_HOLD_TICKS, |_| true);
        assert_eq!(threats.held(9), Some(4), "the hold over");

        threats.record(9, 2, 100.0, THREAT_HOLD_TICKS + 1);
        threats.refresh(THREAT_HOLD_TICKS + 1, |slot| slot != 4);
        assert_eq!(threats.held(9), Some(2), "a dead choice lets go at once");

        threats.refresh(THREAT_HOLD_TICKS + THREAT_WINDOW_TICKS, |_| true);
        assert_eq!(threats.held(9), Some(2), "the last blow's last tick");
        threats.refresh(THREAT_HOLD_TICKS + 1 + THREAT_WINDOW_TICKS, |_| true);
        assert_eq!(threats.held(9), None, "every blow out of the window");
        assert!(threats.is_empty());
    }
}
