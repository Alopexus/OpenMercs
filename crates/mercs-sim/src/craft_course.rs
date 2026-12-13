//! **A flying craft re-probes its way at the player's cadence, so it flies
//! a course past the ground instead of weaving** (wave 5, R13; the owner's
//! Q4 of stage 10: "The pirate dropship also flies towards nav alpha
//! weaving back and forth like it's drunk, that may need a fix", and of
//! sig4: "it's pirate dropship has the same problems as sig3"; asked
//! "Classic too?": "Yes, classic too").
//!
//! **What both builds do.** The avoidance pass (16-bit `0x100643E1`, 8-bit
//! `0x1004A330`) is cached: an AI actor re-probes 90 ticks after a refresh
//! that found an obstacle and 181 after one that found none, and on every
//! cached tick the commands it wrote stand; only the player's object
//! re-probes every 10 (`ai-targeting-and-navigation.md`, *Cadence*). A
//! blocked fan writes up to the full yaw, and a hand-back lets the pursuit
//! turn straight at its goal, each held for those 90 ticks. A Mech at 10
//! m/s turns a few degrees in half a second; sig3's and sig4's pirate
//! DropShip (`DROPZ`, raw class 8, 74 m/s, the wide yaw envelope) turns 40
//! degrees and covers 37 m, so it swings past the clear heading each
//! refresh: the pass turns it off the ridge beside its route, the pursuit
//! turns it back into the ridge, and so on to Nav Alpha, a two-second
//! swing of 40 degrees either way (measured on the owner's flights,
//! `r10_steering_tests`, and over the archive world in `flying_craft`).
//! Its probes run level at its height, 26 m, and the straight line to Nav
//! Alpha crosses a ridge 140 m high, so the pass is right to see it.
//!
//! **The correction, both presets** (`RULE` version 63, a placeholder):
//! under [`CraftCourse::Prompt`] a flying craft ([`crate::mech::MechState::flies`],
//! raw class 2 or 8) re-probes no later than [`PROMPT_TICKS`] after any
//! refresh, the player's own cadence (`ticks + 10`), so it turns until its
//! way is clear and no further, and holds the course the ground leaves it.
//! The pass, its fan, its side, its yaw and its crawl are the recovered
//! (or Enhanced's round) pass's own; only the refresh comes sooner.
//! [`CraftCourse::Cached`] is both builds' cadence, the rule every recording
//! made before version 63 replays under.

use crate::steering::AvoidanceState;

/// **When a flying craft re-probes its way.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftCourse {
    /// Both builds: 90 ticks after a refresh that met something, 181 after
    /// one that met nothing.
    #[default]
    Cached,
    /// The correction: no later than [`PROMPT_TICKS`] after any refresh.
    Prompt,
}

impl CraftCourse {
    /// The lever's word: `cached` or `prompt`.
    #[must_use]
    pub fn from_lever(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "cached" | "classic" | "original" => Some(Self::Cached),
            "prompt" => Some(Self::Prompt),
            _ => None,
        }
    }
}

/// The player's object's cadence (`ticks + 10`), which both builds give it
/// alone.
pub const PROMPT_TICKS: i32 = 10;

/// **Bring a flying craft's next refresh forward** under
/// [`CraftCourse::Prompt`], after the pass has run at `tick`: nothing for
/// anything that does not fly or under [`CraftCourse::Cached`].
pub fn prompt(rule: CraftCourse, flies: bool, state: &mut AvoidanceState, tick: i32) {
    if rule == CraftCourse::Prompt && flies {
        state.next_refresh_tick = state.next_refresh_tick.min(tick + PROMPT_TICKS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flyer_re_probes_at_the_player_s_cadence_and_nothing_else_does() {
        let cached = AvoidanceState {
            next_refresh_tick: 1_090,
            ..AvoidanceState::default()
        };
        let mut state = cached;
        prompt(CraftCourse::Cached, true, &mut state, 1_000);
        assert_eq!(state, cached);
        prompt(CraftCourse::Prompt, false, &mut state, 1_000);
        assert_eq!(state, cached);
        prompt(CraftCourse::Prompt, true, &mut state, 1_000);
        assert_eq!(state.next_refresh_tick, 1_010);
        // A refresh already due sooner keeps its tick.
        let mut soon = AvoidanceState {
            next_refresh_tick: 1_004,
            ..AvoidanceState::default()
        };
        prompt(CraftCourse::Prompt, true, &mut soon, 1_000);
        assert_eq!(soon.next_refresh_tick, 1_004);
        assert_eq!(CraftCourse::from_lever("prompt"), Some(CraftCourse::Prompt));
        assert_eq!(CraftCourse::from_lever("cached"), Some(CraftCourse::Cached));
    }
}
