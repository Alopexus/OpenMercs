//! **A net game's own lines in a space of their own** under the Enhanced
//! HUD (ADR 0134): the kills line and the message bar's two lines the
//! network client puts up (who exited, the pilot's ending, the match's end
//! and its result), drawn in the HUD's own face in a band under the
//! compass, where no other element of it stands.
//!
//! Before this they were the recovered HUD's: the bar's plate across the
//! top of the frame, its top line over the compass tape (the night's
//! report: "the end line is hard to read"), and `Kills: N` at the
//! recovered element 29. The owner, 2026-11-03: "we will want them to
//! occupy a space of their own."
//!
//! **The band** (a 1080-line frame's units, about the frame's middle
//! across): the kills from 156, under the cockpit mode's indicator (its
//! foot at 149, [`super::INDICATOR_BOX`]), then the bar's top line and its
//! bottom line on rows of their own, each on a ground of its own as wide as
//! its words, the band ending at 245, over LOCKED ON's box where MISSILE
//! stacks it (its top at 254, [`super::WARNING_TOP`]; the gaps either side
//! keep a 600-line frame's whole pixels apart). The kills are drawn in the
//! running set alone, as the recovered element 29 is. A line
//! is at most [`ROOM`] wide, its words shrunk and then cut to fit: inside
//! the compass's ground, and clear of the lance list and the target's card
//! at 16:10 (960 by 600), the narrowest frame the client offers.
//!
//! **Presentation only**, and only in a net game: drawn where the HUD
//! carries a kills line ([`HudState::kills`], a net game's alone), so a
//! single-player flight's HUD is drawn as before.
//!
//! **`MERCS_NET_LINES`** picks the space: `compass` (the default, the band
//! under the compass) or `bar` (as before, for the owner to compare: the
//! recovered HUD's bar and element 29, nothing here). A band over the
//! console's foot was tried and left: at 16:10 the lock's ring round the
//! reticle reaches down to it and the radar's marks up to it, so no row of
//! a line's height fits between them.

use super::{GREEN, LABEL, PANEL_GROUND, Pen, fitted, text_of};
use crate::instrument::Align;
use mercs_render::hud::{HudState, Lifecycle, MESSAGE_LINES};

/// **Where a net game's lines go** under the Enhanced HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// The band under the compass (the default).
    UnderCompass,
    /// The recovered HUD's bar and kills line, as before ADR 0134.
    Bar,
}

impl Place {
    /// `MERCS_NET_LINES`'s word: `compass` or `bar`; anything else (or
    /// nothing) the default.
    pub(crate) fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("bar") => Self::Bar,
            _ => Self::UnderCompass,
        }
    }
}

/// The flight's place, `MERCS_NET_LINES` read once.
pub(crate) fn place() -> Place {
    static PLACE: std::sync::OnceLock<Place> = std::sync::OnceLock::new();
    *PLACE.get_or_init(|| Place::of(std::env::var("MERCS_NET_LINES").ok().as_deref()))
}

/// **The recovered HUD's state with the net game's lines taken off it**
/// where the Enhanced HUD draws them itself: no bar lines (under the
/// Enhanced HUD the bar carries the net game's alone) and no kills line.
/// As given under the recovered HUD, or where `place` is [`Place::Bar`].
pub(crate) fn recovered(hud: &HudState, place: Place) -> HudState {
    let mut left = *hud;
    if hud.enhanced && place != Place::Bar {
        left.messages = mercs_render::hud::MessageLines::default();
        left.kills = None;
    }
    left
}

/// The band's kills row, its middle, and its ground's height.
const KILLS_ROW: f32 = 167.0;
const KILLS_HEIGHT: f32 = 22.0;
/// How far a ground reaches past its words, either side.
const PAD: f32 = 12.0;
/// The widest a line's ground is: 800, inside the compass's ground (944)
/// and, at 16:10, 77 clear of the lance list's right (387 from the left)
/// and 24 of the target card's left (1,288).
pub(crate) const ROOM: f32 = 800.0;
/// The least a line's words shrink to, and the kills' size.
const LINE_LEAST: f32 = 15.0;
const KILLS_TEXT: f32 = 18.0;

/// **The bar's two lines' rows** at a place: their middles, their grounds'
/// height and their words' size.
struct Rows {
    middles: [f32; MESSAGE_LINES],
    height: f32,
    text: f32,
}

/// Under the compass: from 183 to 245, under the kills.
const UNDER_COMPASS: Rows = Rows {
    middles: [198.0, 230.0],
    height: 30.0,
    text: 22.0,
};

fn rows_at(place: Place) -> Option<&'static Rows> {
    match place {
        Place::UnderCompass => Some(&UNDER_COMPASS),
        Place::Bar => None,
    }
}

/// **The net game's lines** at `place`, over `pen`'s frame: nothing outside
/// a net game or where the bar keeps them.
pub(super) fn draw(pen: &mut Pen<'_, '_>, hud: &HudState, place: Place) {
    let (Some(kills), Some(rows)) = (hud.kills, rows_at(place)) else {
        return;
    };
    let s = pen.s;
    let cx = pen.c.size.0 as f32 / 2.0;
    // The kills, KILLS dim and the count lit, on a ground as wide as both;
    // in the running set alone, as the recovered element 29 is drawn.
    if hud.lifecycle == Lifecycle::Running {
        kills_row(pen, kills, cx, s);
    }
    // The bar's lines, each on its own row as the bar has them.
    for (slot, row) in rows.middles.iter().enumerate() {
        let Some(line) = hud.messages.line(slot) else {
            continue;
        };
        let words = text_of(line);
        if words.is_empty() {
            continue;
        }
        let room = (ROOM - 2.0 * PAD) * s;
        let (words, size) = fitted(pen, &words, rows.text * s, LINE_LEAST * s, room);
        let half = pen.c.atlas.width(size, &words) / 2.0 + PAD * s;
        let y = row * s;
        let h = rows.height * s / 2.0;
        pen.c
            .fill_rect([cx - half, y - h, cx + half, y + h], 0.0, PANEL_GROUND);
        pen.text_centred([cx, y], size, &words, GREEN);
    }
}

/// The kills' row: KILLS and the count, centred on `cx`.
fn kills_row(pen: &mut Pen<'_, '_>, kills: i32, cx: f32, s: f32) {
    let word = "KILLS";
    let count = kills.to_string();
    let gap = 0.5 * KILLS_TEXT * s;
    let word_width = pen.c.atlas.width(KILLS_TEXT * s, word);
    let count_width = pen.c.atlas.width(KILLS_TEXT * s, &count);
    let across = word_width + gap + count_width;
    let y = KILLS_ROW * s;
    let half = across / 2.0 + PAD * s;
    let h = KILLS_HEIGHT * s / 2.0;
    pen.c
        .fill_rect([cx - half, y - h, cx + half, y + h], 0.0, PANEL_GROUND);
    let base = y + pen.c.atlas.cap_height(KILLS_TEXT * s) / 2.0;
    let left = cx - across / 2.0;
    pen.text([left, base], KILLS_TEXT * s, word, LABEL, Align::Left);
    pen.text(
        [left + word_width + gap, base],
        KILLS_TEXT * s,
        &count,
        GREEN,
        Align::Left,
    );
}

/// **Where the lines' grounds stand** at `place` on a frame of `size`, for
/// the tests: the kills' and each line's rectangle (left, top, right,
/// bottom), each line as wide as a line can be.
#[cfg(test)]
pub(super) fn widest_rects(size: (u32, u32), place: Place) -> Vec<[f32; 4]> {
    let s = size.1 as f32 / 1080.0;
    let cx = size.0 as f32 / 2.0;
    let Some(rows) = rows_at(place) else {
        return Vec::new();
    };
    let half = ROOM / 2.0 * s;
    let rect = |middle: f32, height: f32| {
        [
            cx - half,
            (middle - height / 2.0) * s,
            cx + half,
            (middle + height / 2.0) * s,
        ]
    };
    std::iter::once(rect(KILLS_ROW, KILLS_HEIGHT))
        .chain(rows.middles.iter().map(|&m| rect(m, rows.height)))
        .collect()
}
