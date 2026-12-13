//! Heat accumulation, thresholds and thermal shutdown.
//!
//! Heat is `f32` throughout and retains fractional values; the original has no
//! float-to-integer conversion at the update boundary, so fractional weapon
//! heat and fractional dissipation accumulate in the state.
//!
//! See `docs/behavior/heat.md`.

/// The four confirmed heat boundaries.
pub const WARNING_THRESHOLD: f32 = 40.0;
pub const CAUTION_THRESHOLD: f32 = 65.0;
pub const OVERHEAT_THRESHOLD: f32 = 80.0;
pub const SEVERE_THRESHOLD: f32 = 100.0;

/// Ticks the overheat **latch** must have been held before thermal shutdown.
///
/// Not "ticks above the overheat threshold": the gate measures from the moment
/// the latch was taken, and heat plays no part in it thereafter. See [`update`].
///
/// **Recovered statically, and the comparison is confirmed at the instruction
/// level** — a strict `1086 < now - stamp` against the global tick counter.
/// An instrumented capture measured 1,017 to 1,086 ticks across six episodes at
/// three ramp rates, mean 1,051, with the two slow repeats agreeing to a single
/// tick. The *mechanism* is confirmed from both sides: it is a fixed tick gate
/// and not a heat level, since the interval varied 7 percent while peak heat
/// varied 148, which is exactly what a gate that does not read heat produces.
///
/// The shortfall itself is still open, but it is no longer an unread
/// comparison — what it wants now is the captured intervals re-derived with the
/// recovered stamping rule in hand, since "time from the 80 crossing" and "time
/// from the latch" are the same quantity only when the latch was taken on that
/// crossing.
pub const SHUTDOWN_GATE_TICKS: i32 = 1_086;

/// Ticks in shutdown before it can clear, once heat is back at or below the
/// caution threshold.
pub const SHUTDOWN_EXIT_TICKS: i32 = 724;

/// Ticks the severe band's **destruction** gate measures before it kills a
/// Mech that is not overriding.
///
/// `0x10035CB4`: `now - stamp > 0xE24`, against the same stored timestamp the
/// overheat latch writes and the shutdown overwrites. Twenty seconds at 181
/// ticks a second. What it reaches is full-unit destruction — see
/// `docs/behavior/heat.md`, *The severe band*.
pub const SEVERE_GATE_TICKS: i32 = 3_620;

/// The numerator of the override's trial, `0xFA0` at `0x10035C7A`.
///
/// The severe band's override arm draws `random_mod(4000 / delta) < 3` on
/// every update. Dividing by the update delta is what makes the rate per unit
/// **time** rather than per update, which is the frame-rate independence the
/// rest of the module's random gates have: at one tick a step the bound is
/// `4,000` and the expected interval is `4000 / 3` ticks, about 7.4 seconds.
pub const OVERRIDE_TRIAL_NUMERATOR: i32 = 4_000;

/// The trial fires on a draw **below** this, `0x10035C8F`'s `jge` past the
/// call.
pub const OVERRIDE_TRIAL_BELOW: i32 = 3;

/// The bound the override's trial draws against for an update of
/// `delta_ticks`, or `None` for a delta of zero — which the module guards
/// with its own `[0x100A6644] != 0` test at `0x10035C71` before dividing.
#[must_use]
pub fn override_trial_bound(delta_ticks: u32) -> Option<i32> {
    if delta_ticks == 0 {
        return None;
    }
    Some(OVERRIDE_TRIAL_NUMERATOR / delta_ticks as i32)
}

/// The interval the override's own two constants describe, in ticks.
///
/// A trial of [`OVERRIDE_TRIAL_BELOW`] in
/// [`OVERRIDE_TRIAL_NUMERATOR`]`/ delta`, taken once an update, is one event
/// per `numerator / below` ticks whatever the update delta — **1,333 ticks,
/// about 7.4 seconds** at 181 ticks a second. That is the rate the module's
/// arithmetic asks for, and it is derived from the two recovered constants
/// rather than chosen.
///
/// **The module never achieves it**, which is the finding this constant
/// exists for. `random_mod` is a cursor over a fixed **127-entry** table
/// ([`crate::random`]), so a trial's chance is not `3 / bound` but the count
/// of table entries satisfying `entry % bound < 3`, over 127. For every
/// update delta from `1` to `6` — every frame rate at or above 30 a second —
/// **no entry satisfies it at all**, and the override's arm can never run. It
/// becomes winnable only below about 26 frames a second, at one or two
/// entries in 127. So *overriding a shutdown costs nothing* is the module's
/// actual behaviour on any machine that runs it well, and the owner's report
/// is a description of the original rather than of a gap in this project.
pub const OVERRIDE_EPISODE_TICKS: i32 = OVERRIDE_TRIAL_NUMERATOR / OVERRIDE_TRIAL_BELOW;

/// The stamp the severe band measures its destruction gate from.
///
/// **One field in the module** (`+0xDBC`), written by the overheat latch
/// (`0x10035D10`) and overwritten when shutdown is entered (`0x10035C04`), so
/// the later write wins and the gate restarts on shutdown. This project keeps
/// the two writes apart, so the field is reassembled here.
///
/// `None` where the module would read an **uninitialised** zero. See
/// `docs/behavior/heat.md`.
#[must_use]
pub fn severe_gate_stamp(state: &HeatState) -> Option<i32> {
    state.shutdown_since.or(state.overheat_since)
}

/// Cooling is doubled while shut down.
pub const SHUTDOWN_COOLING_MULTIPLIER: f32 = 2.0;

/// Converts a chassis's authored cooling capacity into dissipation per tick.
///
/// ```text
/// dissipation_per_tick = base_cooling * 100 / 131072        // 131072 = 2^17
/// ```
///
/// Evidence `dynamic`, confidence `confirmed` for the arithmetic and `probable`
/// for the constant's exact form: five captures across four distinct chassis
/// each resolve to an integer `base_cooling` present in the archive, one of
/// which is unique archive-wide. Two captures of one chassis on two different
/// planets store bit-identical values, so the scalar is **not**
/// environment-dependent for the planets tested.
#[must_use]
pub fn dissipation_per_tick(base_cooling: i32) -> f32 {
    base_cooling as f32 * 100.0 / 131_072.0
}

/// Recovers the authored cooling capacity from a dissipation value.
///
/// Useful in reverse: a capture identifies its own chassis this way, and some
/// values are unique across the whole archive.
#[must_use]
pub fn base_cooling_from_dissipation(dissipation: f32) -> f32 {
    dissipation * 1310.72
}

/// Which band a heat value falls in. Crossing a band is what the original
/// tests, not the raw value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeatBand {
    Normal,
    Warning,
    Caution,
    Overheat,
    Severe,
}

#[must_use]
pub fn band(heat: f32) -> HeatBand {
    if heat >= SEVERE_THRESHOLD {
        HeatBand::Severe
    } else if heat >= OVERHEAT_THRESHOLD {
        HeatBand::Overheat
    } else if heat >= CAUTION_THRESHOLD {
        HeatBand::Caution
    } else if heat >= WARNING_THRESHOLD {
        HeatBand::Warning
    } else {
        HeatBand::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatState {
    pub current: f32,
    /// Accumulated this update, reset by the surrounding Mech update.
    pub input: f32,
    pub dissipation_per_tick: f32,
    pub shut_down: bool,
    /// Absolute tick at which the overheat condition began, if it is active.
    pub overheat_since: Option<i32>,
    /// Absolute tick at which shutdown began.
    pub shutdown_since: Option<i32>,
    /// The **shutdown override**: bit `0x8` of the flag word at `+0xE40`.
    ///
    /// The shutdown gate requires this to be **clear**, and it is the condition
    /// the reimplementation was missing. The whole chain is recovered:
    ///
    /// 1. the player issues a command — a bare case arm in the input dispatcher
    ///    at `0x100272D9` — which sets a one-frame latch;
    /// 2. the cockpit routine `0x100176CB` consumes that latch the same frame
    ///    and, **only if the Mech is already overheating** and not already
    ///    overridden and not already shut down, emits a message and a sound and
    ///    sets this bit. It then clears the latch unconditionally;
    /// 3. the bit blocks the gate until heat returns to caution, which is its
    ///    only clear. A second `AND 0xFFF7` nearby acts on `+0xE42`, a different
    ///    halfword, and is not this bit.
    ///
    /// So it is an **action, not a setting**: pressing override while cool does
    /// nothing, and one press buys one overheat's worth of suppression.
    ///
    /// **A caller sets this; the kernel only clears it.** That matches the
    /// original, where the setter is an input-driven cockpit routine and the heat
    /// update owns nothing but the clear. `false` is the ordinary case — nobody
    /// pressed override — which is why the gate fires normally in play.
    ///
    /// Reference run 2 is the whole chain seen from outside: its operator was
    /// deliberately driving heat to 105 for a heat capture, pressed override, and
    /// the Mech then fired for twelve thousand ticks without shutting down.
    pub shutdown_inhibited: bool,
    /// Ticks this Mech has spent overriding **above the severe threshold**,
    /// toward the next override episode.
    ///
    /// **Not the module's**, which has no accumulator: it draws a trial every
    /// update instead, and the recovered table cannot win that trial at a
    /// playable frame rate. See [`OVERRIDE_EPISODE_TICKS`]. The severe band
    /// owns this field entirely — the heat kernel neither reads nor clears it.
    pub severe_override_ticks: i32,
    /// What the original's difficulty multiplied the dissipation by at spawn,
    /// `1.0` for an AI actor and at MEDIUM (`crate::difficulty`; ADR 0061, a
    /// placeholder). Recorded so a reader of the chassis's own cooling, the
    /// HUD's count of heat sinks lost, can divide it back out.
    pub dissipation_factor: f32,
}

impl HeatState {
    #[must_use]
    pub fn new(base_cooling: i32) -> Self {
        Self {
            current: 0.0,
            input: 0.0,
            dissipation_per_tick: dissipation_per_tick(base_cooling),
            shut_down: false,
            overheat_since: None,
            shutdown_since: None,
            shutdown_inhibited: false,
            severe_override_ticks: 0,
            dissipation_factor: 1.0,
        }
    }

    /// **Scale the dissipation at spawn** by the difficulty's factor for the
    /// local player (`0x10030CC3`: x1.4 EASY, x1.0 MEDIUM, x0.9 HARD in the
    /// middle temperature band). A heat-sink critical still takes one
    /// unscaled sink's worth afterwards (`0x10037481`), as the original's
    /// does. Non-positive or non-finite factors are ignored.
    pub fn scale_dissipation(&mut self, factor: f32) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        self.dissipation_per_tick *= factor;
        self.dissipation_factor *= factor;
    }

    pub fn add_input(&mut self, heat: f32) {
        self.input += heat;
    }

    #[must_use]
    pub fn band(&self) -> HeatBand {
        band(self.current)
    }
}

/// Advance heat by one update.
///
/// Ordering matters and is the original's: accumulate, clamp at zero, evaluate
/// the **shutdown gate**, and only then run the threshold cascade that takes the
/// latch. The gate is deliberately first, and it is why a latch left over from a
/// previous update can fire before this update's heat is classified.
///
/// ## The latch, and what it does not do
///
/// Three properties of the original that a plain reading of "overheat for 1,086
/// ticks" does not give, all read from `0x10035A9B`:
///
/// - **The latch is taken in a band, not on a crossing.** It is set only while
///   heat is in `(80, 100]`. An update that carries heat from below the overheat
///   threshold to above the severe one — an alpha strike from a cool start —
///   passes straight to the severe branch and latches nothing.
/// - **The gate never looks at heat.** Once latched it tests the latch, the
///   shutdown state and the clock, and nothing else. Cooling does not stop it.
/// - **Cooling does not clear the latch either.** The only clear is the
///   shutdown-exit path: heat at or below caution, *already shut down*, and more
///   than [`SHUTDOWN_EXIT_TICKS`] since shutdown began. So crossing the overheat
///   threshold commits a Mech to a shutdown ~6 seconds later even if it stops
///   firing immediately and cools to zero.
///
/// The third was verified at the instruction level as well as through the
/// decompiler, because it is the one with visible gameplay consequences. See
/// `docs/behavior/heat.md`.
///
/// `powered_down`: the pilot has shut the reactor down by hand
/// (`MechState::powered_down`), which is the lifecycle's state `3` as a
/// heat shutdown is, so its cooling doubles too.
pub fn update(state: &mut HeatState, absolute_ticks: i32, delta_ticks: u32, powered_down: bool) {
    let multiplier = if state.shut_down || powered_down {
        SHUTDOWN_COOLING_MULTIPLIER
    } else {
        1.0
    };
    let net = state.input - multiplier * state.dissipation_per_tick * delta_ticks as f32;
    state.current += net;
    if state.current < 0.0 {
        state.current = 0.0;
    }
    state.input = 0.0;

    // The gate, before the cascade and independent of heat. Strict comparison:
    // the transition happens on the first update *after* the stated count, not
    // at equality.
    //
    // All four of the original's conditions are here: the overheat flag
    // (`overheat_since`), the second flag clear (`shutdown_inhibited`), the state
    // not already being shutdown (`shut_down`), and the tick comparison.
    //
    // `shutdown_inhibited` is the recovered override, set by a caller on the
    // player's command and cleared here at caution. Unset is the ordinary case,
    // so this fires normally in play — and reference run 2, where it was set,
    // does not. See `docs/behavior/heat.md`.
    if !state.shut_down && !state.shutdown_inhibited {
        if let Some(since) = state.overheat_since {
            if absolute_ticks - since > SHUTDOWN_GATE_TICKS {
                state.shut_down = true;
                state.shutdown_since = Some(absolute_ticks);
            }
        }
    }

    // The cascade. Its bands are exclusive, which is what confines the latch to
    // `(80, 100]` and the exit to at-or-below caution.
    if state.current > SEVERE_THRESHOLD {
        // The severe branch takes no part in latching. `SEVERE_GATE_TICKS` is
        // its own gate and is not implemented here: its effect is a helper this
        // kernel does not own, and it measures from the *same* stored timestamp
        // the latch uses — which shutdown overwrites — so it restarts on
        // shutdown rather than running from the overheat crossing.
    } else if state.current > OVERHEAT_THRESHOLD {
        if state.overheat_since.is_none() {
            state.overheat_since = Some(absolute_ticks);
        }
    } else if state.current <= CAUTION_THRESHOLD {
        if state.shut_down {
            if let Some(since) = state.shutdown_since {
                if absolute_ticks - since > SHUTDOWN_EXIT_TICKS {
                    state.shut_down = false;
                    state.shutdown_since = None;
                    state.overheat_since = None;
                }
            }
        }
        // **The override lapses at caution, and takes the overheat latch with
        // it.** `0x10035E4C`–`0x10035E8A`: with `+0xE40 & 8` set the arm clears
        // `& 8` **and** `& 4`, the latch itself — both, and only when the
        // override was in force.
        //
        // **Clearing only the override is a trap**, and the owner flew it: the
        // latch is what the shutdown gate measures from, so an overridden Mech
        // that had kept a stale `overheat_since` shut down the instant the
        // override lapsed, at whatever heat it happened to be passing. The
        // override survives exactly as long as the heat that provoked it, and
        // when it goes the provocation goes with it.
        if state.shutdown_inhibited {
            state.shutdown_inhibited = false;
            state.overheat_since = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A shutdown by hand cools twice as fast** as running, as a heat
    /// shutdown does: the multiplier reads the lifecycle's state `3`.
    #[test]
    fn a_shutdown_by_hand_doubles_the_cooling() {
        let fell = |powered_down| {
            let mut state = HeatState::new(20);
            state.current = 50.0;
            update(&mut state, 1, 100, powered_down);
            50.0 - state.current
        };
        assert!((fell(true) - 2.0 * fell(false)).abs() < 1e-4);
    }

    /// **An override that lapses must take the latch with it.** The owner
    /// flew an overridden shutdown and watched the Mech shut down anyway "on
    /// reaching a heat of 70 or so": the override cleared at caution but
    /// `overheat_since` did not, and the gate measures from that — so the
    /// shutdown fired the instant the override went, long past its own
    /// deadline. `0x10035E4C` clears `+0xE40 & 8` and `& 4` together.
    #[test]
    fn an_overrides_lapse_clears_the_latch_that_provoked_it() {
        let mut state = HeatState::new(32);
        let mut tick = 0;
        // Over the threshold long enough to latch and then to be well past
        // the shutdown gate.
        state.current = OVERHEAT_THRESHOLD + 5.0;
        for _ in 0..(SHUTDOWN_GATE_TICKS + 10) {
            tick += 1;
            update(&mut state, tick, 0, false);
            state.current = OVERHEAT_THRESHOLD + 5.0;
            // Answered on the first update that latches.
            if state.overheat_since.is_some() {
                state.shutdown_inhibited = true;
            }
        }
        assert!(!state.shut_down, "the override held it up");
        assert!(state.overheat_since.is_some(), "and the latch is still on");

        // Now let it cool through caution, which lapses the override.
        state.current = CAUTION_THRESHOLD - 1.0;
        tick += 1;
        update(&mut state, tick, 0, false);
        assert!(!state.shutdown_inhibited, "the override has lapsed");
        assert!(
            state.overheat_since.is_none(),
            "and the latch went with it, or the next update shuts down at once"
        );

        // The proof: another update at a middling heat does not shut down.
        state.current = CAUTION_THRESHOLD + 2.0;
        tick += 1;
        update(&mut state, tick, 0, false);
        assert!(!state.shut_down, "nothing to fire on");
    }

    /// The four archive values a capture identified, and the dissipation each
    /// produces. Reproduced from docs/behavior/heat.md.
    #[test]
    fn dissipation_reproduces_the_measured_values() {
        for (cooling, expected) in [
            (10, 0.007_629_395_f32),
            (26, 0.019_836_426),
            (28, 0.021_362_305),
            (32, 0.024_414_063),
        ] {
            let actual = dissipation_per_tick(cooling);
            assert!(
                (actual - expected).abs() < 1e-8,
                "cooling {cooling}: {actual} vs {expected}"
            );
            // And back again, which is how a capture names its own chassis.
            assert!((base_cooling_from_dissipation(actual) - cooling as f32).abs() < 1e-3);
        }
    }

    #[test]
    fn the_bands_sit_on_the_recovered_thresholds() {
        assert_eq!(band(39.9), HeatBand::Normal);
        assert_eq!(band(40.0), HeatBand::Warning);
        assert_eq!(band(64.9), HeatBand::Warning);
        assert_eq!(band(65.0), HeatBand::Caution);
        assert_eq!(band(80.0), HeatBand::Overheat);
        assert_eq!(band(100.0), HeatBand::Severe);
    }

    #[test]
    fn heat_retains_fractional_values() {
        let mut state = HeatState::new(32);
        state.add_input(0.5);
        update(&mut state, 1, 0, false);
        assert_eq!(state.current, 0.5);
        state.add_input(0.25);
        update(&mut state, 2, 0, false);
        assert_eq!(state.current, 0.75);
    }

    #[test]
    fn cooling_cannot_drive_heat_below_zero() {
        let mut state = HeatState::new(32);
        state.current = 0.1;
        update(&mut state, 1, 1_000, false);
        assert_eq!(state.current, 0.0);
    }

    #[test]
    fn the_input_accumulator_is_reset_by_the_update() {
        let mut state = HeatState::new(32);
        state.add_input(10.0);
        update(&mut state, 1, 0, false);
        assert_eq!(state.input, 0.0);
        update(&mut state, 2, 0, false);
        assert_eq!(state.current, 10.0, "input was applied twice");
    }

    /// The gate is strict, so shutdown happens on the first update *after* the
    /// stated count rather than at equality.
    /// **The gate's second condition holds the shutdown off entirely.**
    ///
    /// Bit `0x8` of the flag word at `+0xE40` must be *clear* for shutdown to
    /// fire. This is the condition reference run 2 proved exists: it latched,
    /// then fired for twelve thousand ticks with every other condition satisfied
    /// and never shut down. Without this the kernel shuts down at the gate.
    #[test]
    fn the_second_flag_blocks_the_shutdown_however_long_the_gate_has_run() {
        let mut state = HeatState::new(32);
        state.shutdown_inhibited = true;
        state.current = 85.0;
        update(&mut state, 0, 0, false);
        assert!(state.overheat_since.is_some(), "the latch is unaffected");

        // Ten times the gate, and it never fires.
        for tick in 1..=(SHUTDOWN_GATE_TICKS * 10) {
            update(&mut state, tick, 0, false);
        }
        assert!(!state.shut_down, "the second flag is the binding condition");

        // Clearing it lets the very next update through, so the block is the
        // only thing that was holding it.
        state.shutdown_inhibited = false;
        update(&mut state, SHUTDOWN_GATE_TICKS * 10 + 1, 0, false);
        assert!(state.shut_down);
    }

    /// **The override lapses at caution, and only there.** It is an action that
    /// buys one overheat's worth of suppression, not a setting that persists.
    ///
    /// The clear is deliberately not conditional on a shutdown having happened:
    /// the original clears the bit in the caution branch whether or not the
    /// shutdown it suppressed ever ran, which is the case this exercises.
    #[test]
    fn the_override_lapses_when_heat_returns_to_caution() {
        let mut state = HeatState::new(32);
        state.shutdown_inhibited = true;
        state.current = 85.0;
        update(&mut state, 0, 0, false);
        assert!(state.overheat_since.is_some());

        // Still hot, well past the gate: held off, and the override stands.
        update(&mut state, SHUTDOWN_GATE_TICKS + 1, 0, false);
        assert!(!state.shut_down);
        assert!(state.shutdown_inhibited);

        // Above caution is not enough to clear it.
        state.current = 70.0;
        update(&mut state, SHUTDOWN_GATE_TICKS + 2, 0, false);
        assert!(state.shutdown_inhibited, "70 is above caution");

        // At caution it lapses, without any shutdown having occurred.
        state.current = 60.0;
        update(&mut state, SHUTDOWN_GATE_TICKS + 3, 0, false);
        assert!(!state.shutdown_inhibited);
        assert!(!state.shut_down, "and none was suppressed into happening");
    }

    #[test]
    fn shutdown_waits_the_full_gate_and_the_comparison_is_strict() {
        let mut state = HeatState::new(32);
        state.current = 90.0;
        update(&mut state, 0, 0, false);
        assert_eq!(state.overheat_since, Some(0));

        update(&mut state, SHUTDOWN_GATE_TICKS, 0, false);
        assert!(!state.shut_down, "shut down at equality");

        update(&mut state, SHUTDOWN_GATE_TICKS + 1, 0, false);
        assert!(state.shut_down, "did not shut down one tick past the gate");
    }

    /// **Cooling does not clear the overheat latch.** Not by dropping under the
    /// overheat line, and not by reaching caution either — the only clear is the
    /// shutdown-exit path.
    ///
    /// This test previously asserted that cooling to caution cleared it, which
    /// was an invention: the original's clear is guarded by `state == 3`, read
    /// both from the decompiler and from the instructions at `0x10035E08`.
    #[test]
    fn cooling_does_not_clear_the_overheat_latch() {
        let mut state = HeatState::new(32);
        state.current = 90.0;
        update(&mut state, 0, 0, false);
        assert!(state.overheat_since.is_some());

        state.current = 79.0;
        update(&mut state, 1, 0, false);
        assert!(state.overheat_since.is_some());

        state.current = 64.0;
        update(&mut state, 2, 0, false);
        assert!(
            state.overheat_since.is_some(),
            "the latch is not cleared by cooling; only a completed shutdown clears it"
        );

        state.current = 0.0;
        update(&mut state, 3, 0, false);
        assert!(state.overheat_since.is_some(), "not even at zero heat");
    }

    /// And the consequence, which is the visible one: **crossing the overheat
    /// threshold commits the Mech to a shutdown**, whatever it does afterwards.
    /// Stop firing immediately, cool to nothing, and it shuts down anyway on the
    /// first update past the gate.
    ///
    /// The gate reads the latch and the clock. It never reads heat — which is
    /// also what the capture shows from the other side, since peak heat at
    /// shutdown varied 148 percent while the interval varied 7.
    #[test]
    fn crossing_the_overheat_threshold_commits_the_mech_to_a_shutdown() {
        let mut state = HeatState::new(32);
        state.current = 81.0;
        update(&mut state, 0, 0, false);
        assert_eq!(state.overheat_since, Some(0));

        // Cold, long before the gate expires, and firing nothing.
        state.current = 0.0;
        update(&mut state, SHUTDOWN_GATE_TICKS - 1, 0, false);
        assert!(!state.shut_down);
        assert_eq!(state.current, 0.0, "stone cold");

        update(&mut state, SHUTDOWN_GATE_TICKS + 1, 0, false);
        assert!(
            state.shut_down,
            "the gate fires on the latch and the clock, not on heat"
        );
    }

    /// **The latch is taken in a band.** An update that carries heat from below
    /// the overheat threshold to above the severe one latches nothing, because
    /// the cascade's severe branch is taken instead and no arm below it runs.
    ///
    /// Reachable: an alpha strike from a cool start adds far more than twenty
    /// heat in one update.
    #[test]
    fn heat_that_jumps_past_the_severe_threshold_latches_nothing() {
        let mut state = HeatState::new(32);
        state.current = 75.0;
        state.add_input(30.0);
        update(&mut state, 0, 0, false);
        assert!(state.current > SEVERE_THRESHOLD);
        assert!(
            state.overheat_since.is_none(),
            "the severe branch takes no part in latching"
        );

        // It latches as soon as it cools back into the band, and the gate runs
        // from *that* moment rather than from the crossing it skipped.
        state.current = 90.0;
        update(&mut state, 500, 0, false);
        assert_eq!(state.overheat_since, Some(500));
    }

    #[test]
    fn cooling_doubles_while_shut_down() {
        let mut hot = HeatState::new(32);
        hot.current = 90.0;
        hot.shut_down = true;
        let mut cool = HeatState::new(32);
        cool.current = 90.0;
        update(&mut hot, 1, 100, false);
        update(&mut cool, 1, 100, false);
        let shed_hot = 90.0 - hot.current;
        let shed_cool = 90.0 - cool.current;
        assert!((shed_hot - 2.0 * shed_cool).abs() < 1e-4);
    }

    #[test]
    fn shutdown_clears_only_after_its_own_gate_and_below_caution() {
        let mut state = HeatState::new(32);
        state.shut_down = true;
        state.shutdown_since = Some(0);
        state.current = 90.0;

        update(&mut state, SHUTDOWN_EXIT_TICKS + 1, 0, false);
        assert!(state.shut_down, "cleared while still hot");

        state.current = 60.0;
        update(&mut state, SHUTDOWN_EXIT_TICKS, 0, false);
        assert!(state.shut_down, "cleared at equality");

        update(&mut state, SHUTDOWN_EXIT_TICKS + 1, 0, false);
        assert!(!state.shut_down);
    }
}
