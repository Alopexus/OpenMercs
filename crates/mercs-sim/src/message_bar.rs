//! The message bar: two slots of text across the top and bottom of the frame.
//!
//! Everything that speaks to the pilot in words ends up here. Betty's lines
//! post their `words` to it (`0x1001037A` and `0x1001054E`, from the
//! committer that also plays the clip), and so do the mission's own banners —
//! *Exiting Mission Area…* and the viewpoint line ([`crate::mission_end`]).
//! Until now this project queued the words and drew none of them.
//!
//! ```text
//! 0x10042D4E  post(text, font, duration, priority) -> was it taken
//! 0x10042EBF  draw: per slot, blit MSGBAR into its rect, then the text
//! 0x10042BD0  the layout, once, from the sprite's own size
//! ```
//!
//! See `docs/behavior/message-bar.md`.

/// How many slots the bar has: `0x10042E2A` and `0x10042ED7` both stop at 2.
///
/// Slot `0` is the top of the frame and slot `1` the bottom — the layout's
/// only difference between them is the sign it moves the rect by
/// (`0x10042C67`).
pub const SLOTS: usize = 2;

/// The text a slot holds: `strncpy(slot, text, 0xFF)` with the terminator
/// forced at `0xFF` (`0x10042E58`–`0x10042E75`).
pub const LINE_BYTES: usize = 0xFF;

/// The priority the search starts from, `0x29A` at `0x10042D69`.
///
/// Nothing posts at or above it, so the first evictable slot always wins the
/// comparison. Kept because it is what bounds the search.
pub const PRIORITY_CEILING: i32 = 0x29A;

/// What a computer line posts at: `0x10042D4E(words, 0, 0x712, 0x32)`.
pub const VOICE_PRIORITY: i32 = 0x32;
/// How long a computer line holds the bar: `0x712`, ten seconds.
pub const VOICE_DURATION_TICKS: i32 = 0x712;

/// What the mission's own banners post at: `0x64`, above a voice line, so an
/// ending is not pushed off the bar by Betty.
pub const BANNER_PRIORITY: i32 = 0x64;

/// One slot's contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    text: [u8; LINE_BYTES],
    len: usize,
    /// `+0x10`: what it takes to evict this line.
    priority: i32,
    /// `+0x1C`: the absolute tick it comes down on.
    expires: i32,
    /// `+0x0C`: whether the slot holds anything.
    live: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            text: [0; LINE_BYTES],
            len: 0,
            priority: 0,
            expires: 0,
            live: false,
        }
    }
}

impl Slot {
    /// The words, as far as they were kept.
    #[must_use]
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.text[..self.len]).unwrap_or("")
    }

    #[must_use]
    pub fn live(&self) -> bool {
        self.live
    }

    /// What it takes to evict this line.
    #[must_use]
    pub fn priority(&self) -> i32 {
        self.priority
    }
}

/// The bar's two slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MessageBar {
    slots: [Slot; SLOTS],
}

impl MessageBar {
    /// Post a line, and answer whether the bar took it.
    ///
    /// **The choice of slot is the whole of `0x10042D4E`'s first half**, and
    /// it is three rules in order:
    ///
    /// 1. **A free slot wins outright** (`0x10042D87`) — the scan stops on it.
    /// 2. Otherwise only a slot whose priority is **not greater** than the new
    ///    line's can be taken (`0x10042DB1`), and among those the **lowest**
    ///    priority (`0x10042DC2`).
    /// 3. On a tie, the one with the **latest expiry** (`0x10042E0A`) — the
    ///    line that would otherwise hold the bar longest.
    ///
    /// A post that finds no slot is dropped and answers `false`. Nothing
    /// queues behind the bar.
    pub fn post(&mut self, text: &str, priority: i32, duration_ticks: i32, now: i32) -> bool {
        let mut chosen: Option<usize> = None;
        let mut best_priority = PRIORITY_CEILING;
        let mut best_expiry = 0;
        for index in 0..SLOTS {
            let slot = &self.slots[index];
            if !slot.live {
                chosen = Some(index);
                break;
            }
            if slot.priority > priority {
                continue;
            }
            if slot.priority < best_priority {
                chosen = Some(index);
                best_priority = slot.priority;
                best_expiry = slot.expires;
            } else if slot.priority == best_priority && best_expiry < slot.expires {
                chosen = Some(index);
                best_expiry = slot.expires;
            }
        }
        let Some(index) = chosen else {
            return false;
        };
        let slot = &mut self.slots[index];
        let bytes = text.as_bytes();
        let take = bytes.len().min(LINE_BYTES);
        slot.text = [0; LINE_BYTES];
        slot.text[..take].copy_from_slice(&bytes[..take]);
        // Truncating on a character boundary, which the module has no notion
        // of: its buffer is bytes and its font is one glyph per byte. A line
        // long enough to hit this is already past the bar's width.
        slot.len = (0..=take)
            .rev()
            .find(|end| text.is_char_boundary(*end))
            .unwrap_or(0);
        slot.priority = priority;
        slot.expires = now + duration_ticks;
        slot.live = true;
        true
    }

    /// Take down whatever has run out, which the draw does as it goes
    /// (`0x10042FAF` clears the live flag on the slot it finds expired).
    ///
    /// The comparison is `now >= expires`, from `0x10042F08`'s `jge`.
    pub fn step(&mut self, now: i32) {
        for slot in &mut self.slots {
            if slot.live && now >= slot.expires {
                *slot = Slot::default();
            }
        }
    }

    /// The slot at an index: `0` the top of the frame, `1` the bottom.
    #[must_use]
    pub fn slot(&self, index: usize) -> Option<&Slot> {
        self.slots.get(index).filter(|slot| slot.live)
    }

    /// Both slots' text, top first, for a renderer.
    #[must_use]
    pub fn lines(&self) -> [Option<&str>; SLOTS] {
        std::array::from_fn(|index| self.slot(index).map(Slot::text))
    }

    /// Take one slot down early.
    pub fn clear_slot(&mut self, index: usize) {
        if let Some(slot) = self.slots.get_mut(index) {
            *slot = Slot::default();
        }
    }

    /// Clear the bar, which a mission's start does.
    pub fn clear(&mut self) {
        self.slots = [Slot::default(); SLOTS];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_two_lines_take_the_two_free_slots() {
        let mut bar = MessageBar::default();
        assert!(bar.post("top", VOICE_PRIORITY, VOICE_DURATION_TICKS, 0));
        assert!(bar.post("bottom", VOICE_PRIORITY, VOICE_DURATION_TICKS, 0));
        assert_eq!(bar.lines(), [Some("top"), Some("bottom")]);
    }

    /// `0x10042DB1`: a slot holding a higher priority is not evictable, so a
    /// full bar of banners swallows a voice line rather than showing it.
    #[test]
    fn a_lower_priority_line_is_dropped_by_a_full_bar() {
        let mut bar = MessageBar::default();
        bar.post("banner one", BANNER_PRIORITY, 1_000, 0);
        bar.post("banner two", BANNER_PRIORITY, 1_000, 0);
        assert!(!bar.post("betty", VOICE_PRIORITY, VOICE_DURATION_TICKS, 0));
        assert_eq!(bar.lines(), [Some("banner one"), Some("banner two")]);
    }

    /// The other way round: a banner takes the slot a voice line is holding,
    /// and the **lowest**-priority one of the two.
    #[test]
    fn a_banner_evicts_the_lowest_priority_line() {
        let mut bar = MessageBar::default();
        bar.post("important", BANNER_PRIORITY, 1_000, 0);
        bar.post("betty", VOICE_PRIORITY, VOICE_DURATION_TICKS, 0);
        assert!(bar.post("ending", BANNER_PRIORITY, 1_000, 0));
        assert_eq!(bar.lines(), [Some("important"), Some("ending")]);
    }

    /// `0x10042E0A`: among equal priorities the line with the **latest**
    /// expiry goes, because it is the one that would hold the bar longest.
    #[test]
    fn a_tie_evicts_the_line_that_would_last_longest() {
        let mut bar = MessageBar::default();
        bar.post("short", VOICE_PRIORITY, 100, 0);
        bar.post("long", VOICE_PRIORITY, 900, 0);
        bar.post("new", VOICE_PRIORITY, 500, 0);
        assert_eq!(bar.lines(), [Some("short"), Some("new")]);
    }

    /// `0x10042F08`'s `jge`: the line comes down on the tick it reaches its
    /// deadline, not the one after.
    #[test]
    fn a_line_comes_down_on_its_deadline() {
        let mut bar = MessageBar::default();
        bar.post("betty", VOICE_PRIORITY, VOICE_DURATION_TICKS, 10);
        bar.step(10 + VOICE_DURATION_TICKS - 1);
        assert_eq!(bar.lines()[0], Some("betty"));
        bar.step(10 + VOICE_DURATION_TICKS);
        assert_eq!(bar.lines()[0], None);
        // And the slot is free again.
        assert!(bar.post("next", VOICE_PRIORITY, VOICE_DURATION_TICKS, 0));
        assert_eq!(bar.lines()[0], Some("next"));
    }

    /// Ten seconds, which is long enough that the voice is still speaking.
    #[test]
    fn a_voice_line_holds_the_bar_for_ten_seconds() {
        assert_eq!(VOICE_DURATION_TICKS, 1_810);
        assert_eq!(VOICE_DURATION_TICKS / 181, 10);
    }

    /// The buffer is bytes, and a line longer than it is cut rather than
    /// refused.
    #[test]
    fn an_over_long_line_is_truncated() {
        let mut bar = MessageBar::default();
        let long = "x".repeat(LINE_BYTES + 40);
        assert!(bar.post(&long, VOICE_PRIORITY, 100, 0));
        assert_eq!(bar.lines()[0].map(str::len), Some(LINE_BYTES));
    }
}
