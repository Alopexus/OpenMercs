//! How a mission stops, which is a separate machine from how it is won.
//!
//! [`crate::mission::MissionState`] answers whether the objectives are done.
//! Nothing in it answers what happens when the player's own Mech is destroyed,
//! and in the original that is not an objective at all — it is a **second**
//! latch, set by a pass that runs for the local player and for nobody else, and
//! read by the same sequencer the objective latch feeds.
//!
//! ```text
//! 0x100158D6  the player-only pass: obj[+0x34], installed at 0x10071EBB
//!             for the actor at [0x100AEA48] and left null for every other
//! 0x1003B7DD  its method: the arms below, which set [0x100AD360]
//! 0x10026391  the sequencer: [0x100A70B0] (objectives) or [0x100A6BF8]
//!             (abort) or [0x100AD360] (the player is gone) -> the ending
//! ```
//!
//! See `docs/behavior/mission-end.md`.

/// Ticks a second, for reading the constants below.
#[cfg(test)]
const TICKS_PER_SECOND: i32 = 181;

/// How long an **ejected** pilot's view is held before the mission ends:
/// `0x389`, armed at `0x1003B826` into the player's own `+0xDBC`.
///
/// Five seconds exactly at 181 ticks a second, and the only pause in the
/// chain — a pilot who rode the Mech down gets none.
pub const EJECTED_HOLD_TICKS: i32 = 0x389;

/// From the latch to the end of the mission: `0x16A`, `0x10026427`.
///
/// Two seconds, and the same figure on both the objective path and the
/// player's-death path.
pub const ENDING_TICKS: i32 = 0x16A;

/// When the ending flushes the computer's voice queue: `0x108`,
/// `0x10026415` into `[0x100A7088]`, spent at `0x100263AE`.
///
/// **Not a banner timer**, which is what it was first read as. `0x100105C5`
/// is the voice queue's own advance, so what this does is cut Betty off about
/// a second and a half into the ending rather than let a ten-second line run
/// over the debrief.
pub const VOICE_FLUSH_TICKS: i32 = 0x108;

/// The banner both entries to the ending post, `0x100904CC` and `0x100904E4` —
/// the same text at two addresses, one per arm.
pub const EXITING_BANNER: &str = "Exiting Mission Area...";
/// How long it is posted for: `0x1536`, thirty seconds — longer than the two
/// seconds the ending itself takes, so it is still up when the viewpoint line
/// joins it on the other slot.
pub const EXITING_BANNER_TICKS: i32 = 0x1536;

/// What the viewpoint hold puts up, `0x100904FC`.
pub const VIEWPOINT_BANNER: &str = "Press SPACEBAR to advance viewpoint, or CTRL-Q to exit.";
/// How long for: `0x58610`, a little over half an hour, which is the module's
/// way of saying until something else takes the bar.
pub const VIEWPOINT_BANNER_TICKS: i32 = 0x58610;

/// The view mode the ejection hold forces, `0x1003B85B`: `0x10023385(4)`.
pub const EJECTED_VIEW_MODE: i32 = 4;

/// The view mode a destroyed player is put into, `0x1003B898`:
/// `0x10023385(1)`.
pub const DESTROYED_VIEW_MODE: i32 = 1;

/// **The networked ending's timer**, `0x100264D3`: in a network game the
/// player's-death arm sets `[0x100A7084] = now + 0x43E` in place of
/// [`ENDING_TICKS`], six seconds at 181 ticks a second, before the viewpoint
/// hold. A pilot's own ending in a net game ([`PilotEnd`]) waits it.
pub const NETWORK_ENDING_TICKS: i32 = 0x43E;

/// **Element 20's phase 2 line** (`docs/behavior/hud.md`): drawn in a network
/// game when the options record's `+8`, regeneration, is set, once the
/// viewpoint hold is up. The HUD's to draw; [`PilotEnd::regeneration_offered`]
/// says when.
pub const REGENERATE_LINE: &str = "Press SPACEBAR to regenerate, or CTRL-Q to exit.";

/// Why the mission stopped.
///
/// **Not an outcome.** The original writes no objective status on this path at
/// all: the result block's outcome code is still whatever the player's group's
/// `+0x38` held, which for a mission that never finished is `0` — and `0` is
/// one of [`crate::result::OUTCOME_FAILURES`]. So a dead player fails the
/// mission by *not having completed it*, not by anything marking it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// The player's star reached a terminal status: `[0x100A70B0]`, latched by
    /// the group loop at `0x10042414`.
    Objectives,
    /// The player's Mech was destroyed with the pilot still aboard:
    /// `+0xDD4 == 4`, the arm at `0x1003B876`.
    PlayerDestroyed,
    /// The player ejected, or was ejected by an ammunition explosion:
    /// `+0xDD4 == 5`, the arm at `0x1003B81D`.
    PlayerEjected,
    /// **The host ended the match** (phase 2's D5): a net game ends by its
    /// objectives or its host, never by one pilot's death. The original's
    /// players left by `CTRL-Q` each; a server has a host to end it.
    Host,
}

/// Where the ending has got to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum EndPhase {
    /// Still flying.
    #[default]
    Running,
    /// The latch is set and the banner is up: `[0x100A7098] = 1`, phase
    /// `[0x100A70B4] = 0`.
    Exiting,
    /// The mission is over and the viewpoint hold is up: phase
    /// `[0x100A70B4] = 1`, `[0x100A6E4C] = 1`.
    Ended,
}

/// What one pass of the sequencer asks the frame to do.
///
/// The module writes straight into the message bar and the voice queue; this
/// owns neither, so it says what happened and the runtime applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ending {
    /// A line to post, with how long for.
    pub banner: Option<(&'static str, i32)>,
    /// The computer's voice queue should be flushed: `0x100105C5(1)`.
    pub flush_voice: bool,
}

/// The two latches and the two timers, as one value.
///
/// **The death latch is armed once and never cleared.** `[0x100AD360]` is
/// written `1` at `0x1003B867` and `0x1003B88E` and back to `0` only by the
/// mission load at `0x10052057`; `[0x100AD37C]`, the ejection hold's own
/// one-shot, is not reset even there — it lives in the uninitialised tail of
/// `.data` and opens at zero, which is why the first ejected pilot of the
/// process is the one whose hold is armed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MissionEnd {
    /// The player-only pass's own one-shots and hold.
    player: PlayerEnd,
    /// `[0x100AD360]`, once something has set it, with why.
    latched: Option<EndReason>,
    /// `[0x100A7084]`: the absolute tick the mission ends on.
    end_tick: Option<i32>,
    /// `[0x100A7088]`: the absolute tick the computer's voice queue is
    /// flushed on.
    voice_flush_at: Option<i32>,
    phase: EndPhase,
}

/// **The player-only pass's own state**, `0x1003B7DD`'s one-shots and the
/// ejection hold: the half of [`MissionEnd`] that watches one pilot. Single
/// player's is the mission's ([`MissionEnd::step_player`]); in a net game each
/// pilot has his own ([`PilotEnd`], phase 2's D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerEnd {
    /// `[0x100AD37C]`: whether the ejection hold has been armed.
    hold_armed: bool,
    /// `[0x100AD378]`: whether the destroyed arm has run. Its own one-shot in
    /// the module, separate from the latch, so a player destroyed after the
    /// objectives have already ended the mission still gets the arm once.
    destroyed_seen: bool,
    /// The player's own `+0xDBC` while the hold runs.
    hold_until: i32,
}

impl PlayerEnd {
    /// The pass's arms on the player's lifecycle word: the view mode the arm
    /// forces, if it forces one, and the latch it sets, if it sets one
    /// (`[0x100AD360]`, which [`MissionEnd::step_player`] takes as the
    /// mission's). See [`MissionEnd::step_player`] for the arms.
    pub fn step(&mut self, lifecycle: i32, now: i32) -> (Option<i32>, Option<EndReason>) {
        match lifecycle {
            crate::movement::power::EJECTED => {
                if !self.hold_armed {
                    self.hold_until = now + EJECTED_HOLD_TICKS;
                    self.hold_armed = true;
                    return (None, None);
                }
                if now < self.hold_until {
                    return (Some(EJECTED_VIEW_MODE), None);
                }
                (None, Some(EndReason::PlayerEjected))
            }
            crate::movement::power::DESTROYED => {
                if self.destroyed_seen {
                    return (None, None);
                }
                self.destroyed_seen = true;
                (Some(DESTROYED_VIEW_MODE), Some(EndReason::PlayerDestroyed))
            }
            _ => (None, None),
        }
    }
}

/// **A pilot's own ending in a net game** (phase 2's D5, ADR 0113 section 7):
/// the player-only pass on his lifecycle ([`PlayerEnd`]) and the sequencer's
/// networked death arm, for him alone. His death or ejection latches **him**,
/// not the match: he is down, the exiting banner goes up, and after
/// [`NETWORK_ENDING_TICKS`] he watches at the viewpoint hold (the viewpoint
/// banner; element 20's [`REGENERATE_LINE`] when the match regenerates).
/// The match ends by its objectives or its host ([`MissionEnd`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PilotEnd {
    player: PlayerEnd,
    /// Why he is down, once he is.
    down: Option<EndReason>,
    /// The tick his viewpoint hold comes up on.
    watch_at: Option<i32>,
    /// [`EndPhase::Running`] flying, [`EndPhase::Exiting`] down and waiting
    /// out the timer, [`EndPhase::Ended`] watching.
    phase: EndPhase,
    /// Whether the match regenerates, as of his hold.
    regeneration: bool,
}

impl PilotEnd {
    /// One pass for the pilot: the view mode the arm forces, and the banner
    /// to post to his bar, with how long for.
    pub fn step(
        &mut self,
        lifecycle: i32,
        now: i32,
        regeneration: bool,
    ) -> (Option<i32>, Option<(&'static str, i32)>) {
        let (view, latch) = self.player.step(lifecycle, now);
        let mut banner = None;
        match self.phase {
            EndPhase::Running => {
                if let Some(reason) = latch {
                    self.down = Some(reason);
                    self.phase = EndPhase::Exiting;
                    self.watch_at = Some(now + NETWORK_ENDING_TICKS);
                    banner = Some((EXITING_BANNER, EXITING_BANNER_TICKS));
                }
            }
            EndPhase::Exiting => {
                if self.watch_at.is_some_and(|at| now > at) {
                    self.watch_at = None;
                    self.phase = EndPhase::Ended;
                    self.regeneration = regeneration;
                    banner = Some((VIEWPOINT_BANNER, VIEWPOINT_BANNER_TICKS));
                }
            }
            EndPhase::Ended => {}
        }
        (view, banner)
    }

    /// Why the pilot is down; `None` while he flies.
    #[must_use]
    pub fn down(&self) -> Option<EndReason> {
        self.down
    }

    /// Where his ending has got to.
    #[must_use]
    pub fn phase(&self) -> EndPhase {
        self.phase
    }

    /// Whether he watches: down, and his viewpoint hold up.
    #[must_use]
    pub fn watching(&self) -> bool {
        self.phase == EndPhase::Ended
    }

    /// Whether element 20 offers him [`REGENERATE_LINE`] (its phase 2): he
    /// watches and the match regenerates.
    #[must_use]
    pub fn regeneration_offered(&self) -> bool {
        self.watching() && self.regeneration
    }
}

impl MissionEnd {
    /// The player-only pass, `0x1003B7DD`, on the player's lifecycle word.
    ///
    /// ```text
    /// case 5:  if !armed:  +0xDBC = now + 0x389;  armed = true
    ///          else if now < +0xDBC:  view = 4
    ///          else:                  [0x100AD360] = 1
    /// case 4:  once:  force feedback;  [0x100AD360] = 1;  view = 1
    /// ```
    ///
    /// The comparison in the ejected arm is `jge` on `now` against the
    /// deadline, so the latch is set on the tick the deadline is *reached*
    /// and not the one after it.
    ///
    /// Returns the view mode the arm forces, if it forces one. A caller with
    /// no camera can ignore it; the mode matters because `0x10023385`
    /// overrides every later request once the latch is set.
    pub fn step_player(&mut self, lifecycle: i32, now: i32) -> Option<i32> {
        let (view, latch) = self.player.step(lifecycle, now);
        if let Some(reason) = latch {
            self.latch(reason);
        }
        view
    }

    /// The objective latch, `0x10042414`: the group loop sets it on the pass
    /// where the **player's** group is no longer running, and takes no
    /// interest in any other group's status.
    pub fn latch_objectives(&mut self) {
        self.latch(EndReason::Objectives);
    }

    /// **The host ends the match** ([`EndReason::Host`], phase 2's D5): the
    /// sequencer takes it as it takes the objectives' latch.
    pub fn latch_host(&mut self) {
        self.latch(EndReason::Host);
    }

    fn latch(&mut self, reason: EndReason) {
        if self.latched.is_none() {
            self.latched = Some(reason);
        }
    }

    /// The sequencer, `0x10026391`, once a frame.
    ///
    /// It does nothing until a latch is set, arms its timers on the frame it
    /// sees one, and moves to [`EndPhase::Ended`] when the end timer passes.
    /// **Both entries take the same timers**: the objective arm at
    /// `0x100263FB` and the player's-death arm at `0x1002645B` differ in what
    /// they do besides — the death arm fades the screen (`0x1002351E`) — and
    /// not in when the mission stops.
    ///
    /// What comes back is what the frame should do to the message bar and the
    /// voice queue, because this owns neither.
    pub fn step(&mut self, now: i32) -> Ending {
        let mut ending = Ending::default();
        if let Some(at) = self.voice_flush_at
            && now > at
        {
            self.voice_flush_at = None;
            ending.flush_voice = true;
        }
        if self.phase != EndPhase::Running {
            if let Some(end) = self.end_tick
                && now > end
            {
                self.end_tick = None;
                self.phase = EndPhase::Ended;
                ending.banner = Some((VIEWPOINT_BANNER, VIEWPOINT_BANNER_TICKS));
            }
            return ending;
        }
        if self.latched.is_none() {
            return ending;
        }
        self.phase = EndPhase::Exiting;
        self.voice_flush_at = Some(now + VOICE_FLUSH_TICKS);
        self.end_tick = Some(now + ENDING_TICKS);
        ending.banner = Some((EXITING_BANNER, EXITING_BANNER_TICKS));
        ending
    }

    /// Why the mission is stopping, once something has latched it.
    #[must_use]
    pub fn reason(&self) -> Option<EndReason> {
        self.latched
    }

    #[must_use]
    pub fn phase(&self) -> EndPhase {
        self.phase
    }

    /// Whether the mission is over — the point a caller hands the result to a
    /// debrief.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.phase == EndPhase::Ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::power;

    #[test]
    fn a_running_player_never_latches() {
        let mut end = MissionEnd::default();
        for tick in 0..1_000 {
            assert_eq!(end.step_player(power::RUNNING, tick), None);
            end.step(tick);
        }
        assert_eq!(end.reason(), None);
        assert_eq!(end.phase(), EndPhase::Running);
        assert!(!end.ended());
    }

    /// `0x1003B876`: no hold at all, and the view goes to mode 1 on the frame
    /// the wreck is seen.
    #[test]
    fn a_destroyed_player_latches_at_once() {
        let mut end = MissionEnd::default();
        assert_eq!(
            end.step_player(power::DESTROYED, 100),
            Some(DESTROYED_VIEW_MODE)
        );
        assert_eq!(end.reason(), Some(EndReason::PlayerDestroyed));
        // The arm is a one-shot: the next frame asks for no view at all.
        assert_eq!(end.step_player(power::DESTROYED, 101), None);
    }

    /// `0x1003B81D`: the deadline is armed on the first frame, the view is
    /// held for `0x389` ticks after it, and the latch lands when it is
    /// reached.
    #[test]
    fn an_ejected_player_is_held_for_five_seconds() {
        let mut end = MissionEnd::default();
        assert_eq!(
            end.step_player(power::EJECTED, 100),
            None,
            "the arming pass"
        );
        assert_eq!(end.reason(), None);
        for tick in 101..100 + EJECTED_HOLD_TICKS {
            assert_eq!(
                end.step_player(power::EJECTED, tick),
                Some(EJECTED_VIEW_MODE),
                "held at {tick}"
            );
            assert_eq!(end.reason(), None, "not latched at {tick}");
        }
        assert_eq!(
            end.step_player(power::EJECTED, 100 + EJECTED_HOLD_TICKS),
            None
        );
        assert_eq!(end.reason(), Some(EndReason::PlayerEjected));
        assert_eq!(EJECTED_HOLD_TICKS, 5 * TICKS_PER_SECOND);
    }

    /// The sequencer's two seconds, and that both entries take them.
    #[test]
    fn the_ending_takes_two_seconds_from_either_latch() {
        for reason in [EndReason::Objectives, EndReason::PlayerDestroyed] {
            let mut end = MissionEnd::default();
            match reason {
                EndReason::Objectives => end.latch_objectives(),
                _ => {
                    end.step_player(power::DESTROYED, 0);
                }
            }
            let armed = end.step(0);
            assert_eq!(end.phase(), EndPhase::Exiting);
            assert_eq!(
                armed.banner,
                Some((EXITING_BANNER, EXITING_BANNER_TICKS)),
                "{reason:?}"
            );
            let mut viewpoint = None;
            for tick in 1..=ENDING_TICKS {
                assert!(end.step(tick).banner.is_none(), "nothing new at {tick}");
            }
            assert!(!end.ended(), "still exiting on the deadline itself");
            let last = end.step(ENDING_TICKS + 1);
            viewpoint = viewpoint.or(last.banner);
            assert!(end.ended(), "{reason:?}");
            assert_eq!(viewpoint, Some((VIEWPOINT_BANNER, VIEWPOINT_BANNER_TICKS)));
            const { assert!(ENDING_TICKS == 2 * 181) };
        }
    }

    /// `0x100263AE`: the voice queue is cut about a second and a half into
    /// the ending, so a ten-second line does not run over the debrief. It is
    /// **not** the banner coming down, which is what it was first read as.
    #[test]
    fn the_ending_cuts_the_voice_off_before_it_finishes() {
        let mut end = MissionEnd::default();
        end.latch_objectives();
        end.step(0);
        for tick in 1..=VOICE_FLUSH_TICKS {
            assert!(!end.step(tick).flush_voice, "not yet at {tick}");
        }
        assert!(end.step(VOICE_FLUSH_TICKS + 1).flush_voice);
        // Once only.
        assert!(!end.step(VOICE_FLUSH_TICKS + 2).flush_voice);
        const { assert!(VOICE_FLUSH_TICKS < ENDING_TICKS) };
    }

    /// The first latch wins: an objective completing on the frame the player
    /// dies does not restart the sequencer or change what the ending says it
    /// was.
    #[test]
    fn the_first_latch_wins() {
        let mut end = MissionEnd::default();
        end.step_player(power::DESTROYED, 0);
        end.latch_objectives();
        assert_eq!(end.reason(), Some(EndReason::PlayerDestroyed));
        end.step(0);
        let at = end.phase();
        end.latch_objectives();
        end.step(1);
        assert_eq!(end.phase(), at);
    }

    /// **A pilot's own ending** (phase 2's D5): destroyed, he is down at once
    /// with the death's view and the exiting banner, and watches after the
    /// networked six seconds; ejected, after the five-second hold as well.
    /// Neither latches anything of the mission's.
    #[test]
    fn a_pilots_own_ending_watches_after_the_networked_timer() {
        for (lifecycle, reason, held) in [
            (power::DESTROYED, EndReason::PlayerDestroyed, 0),
            (power::EJECTED, EndReason::PlayerEjected, EJECTED_HOLD_TICKS),
        ] {
            for regeneration in [false, true] {
                let mut end = PilotEnd::default();
                assert_eq!(end.step(power::RUNNING, 0, regeneration), (None, None));
                let mut banners = Vec::new();
                let mut views = Vec::new();
                let mut down_at = None;
                for now in 1..=held + NETWORK_ENDING_TICKS + 3 {
                    let (view, banner) = end.step(lifecycle, now, regeneration);
                    views.push(view);
                    if let Some((text, _)) = banner {
                        banners.push((now, text));
                    }
                    if down_at.is_none() && end.down().is_some() {
                        down_at = Some(now);
                    }
                }
                let down_at = down_at.expect("down");
                assert_eq!(end.down(), Some(reason));
                assert_eq!(
                    banners,
                    vec![
                        (down_at, EXITING_BANNER),
                        (down_at + NETWORK_ENDING_TICKS + 1, VIEWPOINT_BANNER)
                    ]
                );
                assert!(end.watching());
                assert_eq!(end.regeneration_offered(), regeneration);
                if lifecycle == power::DESTROYED {
                    assert_eq!(views[0], Some(DESTROYED_VIEW_MODE));
                    assert_eq!(down_at, 1);
                } else {
                    assert!(views.contains(&Some(EJECTED_VIEW_MODE)));
                    assert_eq!(down_at, 1 + held);
                }
            }
        }
        const { assert!(NETWORK_ENDING_TICKS == 6 * TICKS_PER_SECOND) };
    }

    /// The host's latch ends the match as the objectives' does.
    #[test]
    fn the_host_ends_the_match() {
        let mut end = MissionEnd::default();
        end.latch_host();
        assert_eq!(end.reason(), Some(EndReason::Host));
        end.step(0);
        assert_eq!(end.phase(), EndPhase::Exiting);
        end.step(ENDING_TICKS + 1);
        assert!(end.ended());
    }
}
