//! **The debrief's figures count** (the owner, 20 December 2026): the
//! mission's reward counts up rapidly from nothing to its amount; half a
//! second after it arrives the company's total counts from what it was
//! before the mission to what it is now, up for a gain and down for a net
//! loss. Purely visual: the settlement is made and saved before the page
//! draws, every control works from the first frame, and any click, key,
//! wheel, touch or pad button finishes both counts at once and still does
//! what it does.
//!
//! **What counts.** The reward is the mission's income: on the desktop the
//! Settlement column's *Compensation*, *Rates and kills* and *Total income*
//! together, on the touch frame its PAY. The total is the balance: the
//! desktop's *Balance after*, the touch frame's BALANCE and the C-BILLS in
//! its header. The expenses, the balance before, the kills and the report's
//! own table stand as they are.
//!
//! **By the clock, not by passes**, as the text that writes itself in is
//! ([`crate::write_in`], whose test clock [`crate::write_in::CLOCK`] stands
//! in here too): a test host runs its passes far faster than real time.
//!
//! **Once a debrief.** A debrief counts the first time it is drawn; shown
//! again after the shell drew anything else, it shows its figures
//! finished. A screen's picture draws them finished (`still`), and the
//! review's lever [`HELD`] holds a moment of the count.
//!
//! **No sound and no setting**: the owner asked for none. The player's
//! *less flashing* does not stop it, as nothing here flashes.

/// **How long the reward takes to count.**
pub const REWARD_SECONDS: f64 = 1.0;

/// **The pause** after the reward arrives, before the total moves.
pub const PAUSE_SECONDS: f64 = 0.5;

/// **How long the total takes to count.**
pub const TOTAL_SECONDS: f64 = 1.0;

/// The whole count, from the first frame to the total settled.
pub const SECONDS: f64 = REWARD_SECONDS + PAUSE_SECONDS + TOTAL_SECONDS;

/// A context key (`f64`, seconds): the count held at that moment, for a
/// review still. Nothing is recorded while it is set.
pub const HELD: &str = "count-up-held";

/// Where the record of the debrief counting lives in the context.
const STORE: &str = "count-up";

/// The debrief counting, or counted.
#[derive(Clone, Copy, Default)]
struct Store {
    /// The debrief, by its figures.
    debrief: Option<egui::Id>,
    /// When it first drew.
    began: f64,
    /// The pass it last drew in; a pass without it ends the visit.
    last_pass: u64,
    /// Counted to the end, finished by a press, or shown again.
    finished: bool,
}

/// **A moment of the count**: seconds since the debrief first drew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    seconds: f64,
}

impl Moment {
    /// The figures as they stand: today's page.
    pub const FINISHED: Self = Self {
        seconds: f64::INFINITY,
    };

    #[must_use]
    pub fn at(seconds: f64) -> Self {
        Self { seconds }
    }

    /// Whether both counts have ended.
    #[cfg(test)]
    #[must_use]
    pub fn finished(self) -> bool {
        self.seconds >= SECONDS
    }

    /// The reward as it stands, counting from nothing to `amount`.
    #[must_use]
    pub fn reward(self, amount: i32) -> i32 {
        counted(0, amount, self.seconds / REWARD_SECONDS)
    }

    /// The company's total as it stands, counting from `before` to `after`
    /// once the reward and the pause are over.
    #[must_use]
    pub fn total(self, before: i32, after: i32) -> i32 {
        let into = self.seconds - REWARD_SECONDS - PAUSE_SECONDS;
        counted(before, after, into / TOTAL_SECONDS)
    }
}

/// **A figure `share` of the way from `from` to `to`**: quick at first and
/// settling into its last digits (a cubic ease out), never past `to`, and
/// exactly `to` from a share of 1.
fn counted(from: i32, to: i32, share: f64) -> i32 {
    if share.is_nan() || share >= 1.0 {
        return to;
    }
    if share <= 0.0 {
        return from;
    }
    let eased = 1.0 - (1.0 - share).powi(3);
    let (from, to) = (i64::from(from), i64::from(to));
    let value = from as f64 + (to - from) as f64 * eased;
    let value = (value.round() as i64).clamp(from.min(to), from.max(to));
    // Between two figures of the shell's own width.
    i32::try_from(value).unwrap_or_default()
}

/// **The debrief's count this pass**: `debrief` names it (by its figures),
/// `still` draws it finished (a screen's picture).
pub fn debrief(context: &egui::Context, still: bool, debrief: egui::Id) -> Moment {
    if let Some(seconds) = context.data(|d| d.get_temp::<f64>(egui::Id::new(HELD))) {
        return Moment::at(seconds);
    }
    if still {
        return Moment::FINISHED;
    }
    let now = context
        .data(|d| d.get_temp::<f64>(egui::Id::new(crate::write_in::CLOCK)))
        .unwrap_or_else(|| context.input(|i| i.time));
    let pass = context.cumulative_pass_nr();
    let pressed = context.input(|i| i.events.iter().any(crate::write_in::finishes));
    let key = egui::Id::new(STORE);
    let mut store = context
        .data(|d| d.get_temp::<Store>(key))
        .unwrap_or_default();
    if store.debrief != Some(debrief) {
        println!("count-up: the debrief's figures begin");
        store = Store {
            debrief: Some(debrief),
            began: now,
            last_pass: pass,
            finished: false,
        };
    } else if !store.finished && pass > store.last_pass + 1 {
        println!("count-up: the debrief shown again, its figures finished");
        store.finished = true;
    }
    store.last_pass = pass;
    let elapsed = (now - store.began).max(0.0);
    if !store.finished && pressed {
        println!("count-up: finished by a press at {elapsed:.2} s");
        store.finished = true;
    }
    if !store.finished && elapsed >= SECONDS {
        println!("count-up: counted in {elapsed:.2} s");
        store.finished = true;
    }
    context.data_mut(|d| d.insert_temp(key, store));
    if store.finished {
        Moment::FINISHED
    } else {
        context.request_repaint();
        Moment::at(elapsed)
    }
}

/// **A counting figure that keeps its place**: `shown` written as `write`
/// writes it, padded at its left to the width of the figure it counts to
/// (`last`), so a figure in the mono face neither shifts nor moves what is
/// beside it. The figure counted to is `last`'s own text.
#[must_use]
pub fn figure(shown: i32, last: i32, write: impl Fn(i32) -> String) -> String {
    let text = write(shown);
    let width = write(last).chars().count();
    format!("{text:>width$}")
}

/// Whether a debrief is counting: a test's look at the record.
#[cfg(test)]
pub fn counting(context: &egui::Context) -> bool {
    context
        .data(|d| d.get_temp::<Store>(egui::Id::new(STORE)))
        .is_some_and(|s| s.debrief.is_some() && !s.finished)
}

#[cfg(test)]
mod tests;
