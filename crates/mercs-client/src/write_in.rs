//! **Text that writes itself in** (the owner, 20 December 2026): a
//! briefing's ORDERS and JOURNAL, and a MercNet article, draw in letter by
//! letter, quickly, each letter lit brightly as it arrives and cooling to its
//! own colour. Purely visual: any click, key or pad button finishes it at
//! once and still does what it does, and every control on the page works
//! while it runs.
//!
//! **The page is laid out whole from the first frame.** The text is drawn
//! exactly as it is today and only the colours of its letters are changed
//! afterwards, in the shapes the page painted: a letter not yet reached is
//! transparent, so nothing below or beside it moves and no line re-wraps.
//! Once every letter has cooled nothing is changed at all, so the finished
//! page is today's page, pixel for pixel.
//!
//! **Less flashing takes away the glow alone** (the owner, 20 December
//! 2026): the letters write in as fast, with the same sound and the same
//! skip, but each is its own colour from the moment it is reached, so
//! nothing on the page is ever brighter than the finished page.
//!
//! **By the clock, not by passes.** The shell draws at the display's rate
//! and a test host runs its passes far faster than real time, so the effect
//! reads the toolkit's input time ([`CLOCK`] overrides it for a test).
//!
//! **Once a visit.** A page writes in the first time it is shown in a visit
//! to its screen; coming back to it in the same visit (the other tab and
//! back, or another article and back) shows it finished. Leaving the screen
//! ends the visit.
//!
//! **Only what is on screen writes in.** The toolkit paints only the labels
//! a scroll area shows, so the letters counted are the visible ones; a
//! scroll by the wheel or a finger finishes the text, as any press does.
//!
//! **The sound**: the original shell's text-draw sample (item 50 of
//! `DATABASE.MW2`'s sound run, `docs/behavior/shell-audio.md`) loops while
//! letters are drawn. The request is held here, [`Store::running`], logged as
//! it starts and stops, and read by the shell after each frame through
//! [`sounding`]; the shell's sound player loops it beside the room's bed
//! (`crate::shell_sound::ShellSound::text_draw`).

use std::sync::Arc;

use egui::epaint::{Color32, TextShape};

/// **How fast letters arrive**: 600 a second, ten a frame at 60 Hz.
/// Measured on the screen self-test's contract review: the Jandex orders'
/// visible page is 863 letters on the desktop (1.7 s with the cooling) and
/// 677 on touch; its MercNet article, which fills the desktop's pane, 1,740
/// (3.2 s) and 1,127 on touch.
pub const LETTERS_PER_SECOND: f64 = 600.0;

/// **How long a letter takes to cool** from bright to its own colour.
pub const COOLING_SECONDS: f64 = 0.3;

/// How far toward white a letter starts: its colour is still in it.
const HOT: f32 = 0.85;

/// A context key (`f64`, seconds) that stands in for the toolkit's input
/// time: a test's clock.
pub const CLOCK: &str = "write-in-clock";

/// A context key (`f32`, `0.0..=1.0`): the write-in held at that share of
/// its length, for a review still. Nothing is recorded while it is set.
pub const HELD: &str = "write-in-held";

/// A context key (`bool`) that stands in for the player's *Less flashing*
/// ([`crate::graphics_settings::reduce_flashing`]): a test's setting, as
/// the setting is the whole process's.
pub const LESS_FLASHING: &str = "write-in-less-flashing";

/// Where the visit's record lives in the context.
const STORE: &str = "write-in";

/// The visit's record.
#[derive(Clone, Default)]
struct Store {
    /// The screen the pages belong to.
    visit: Option<egui::Id>,
    /// The pass the visit last drew a page in; a pass without one ends it.
    last_pass: u64,
    /// The pages already shown in this visit.
    seen: Vec<egui::Id>,
    /// The page writing in now: the sound's request.
    running: Option<Running>,
}

#[derive(Clone, Copy)]
struct Running {
    page: egui::Id,
    name: &'static str,
    began: f64,
    /// The letters on screen at the last pass.
    letters: usize,
}

/// How long `letters` take to write in and cool.
#[must_use]
pub fn seconds_for(letters: usize) -> f64 {
    letters as f64 / LETTERS_PER_SECOND + COOLING_SECONDS
}

/// **One page of text that writes itself in**: `add` draws it as it is
/// drawn today. `visit` names the screen, `page` the text within it, and
/// `name` says which in the log. `still` holds the page finished (a
/// screen's picture). Under the player's *Less flashing* the page writes
/// in all the same, with no glow.
pub fn page<R>(
    ui: &mut egui::Ui,
    still: bool,
    visit: egui::Id,
    page: egui::Id,
    name: &'static str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let context = ui.ctx().clone();
    // Less flashing takes away the glow alone (the owner, 20 December
    // 2026): the letters still write in, with the sound, each in its own
    // colour from the moment it is reached.
    let glow = !context
        .data(|d| d.get_temp::<bool>(egui::Id::new(LESS_FLASHING)))
        .unwrap_or_else(crate::graphics_settings::reduce_flashing);
    if let Some(share) = context.data(|d| d.get_temp::<f32>(egui::Id::new(HELD))) {
        let share = f64::from(share.clamp(0.0, 1.0));
        let (out, letters) = paint(ui, add, glow, |letters| Some(share * seconds_for(letters)));
        println!(
            "write-in: {name} held at {share:.2} of {letters} letters ({:.2} s)",
            seconds_for(letters)
        );
        return out;
    }
    if still {
        return add(ui);
    }
    let now = context
        .data(|d| d.get_temp::<f64>(egui::Id::new(CLOCK)))
        .unwrap_or_else(|| context.input(|i| i.time));
    let pass = context.cumulative_pass_nr();
    let pressed = context.input(|i| i.events.iter().any(finishes));
    let key = egui::Id::new(STORE);
    let mut store = context
        .data(|d| d.get_temp::<Store>(key))
        .unwrap_or_default();
    if store.visit != Some(visit) || pass > store.last_pass + 1 {
        if let Some(running) = store.running {
            println!("write-in: {} left unfinished", running.name);
        }
        store = Store {
            visit: Some(visit),
            ..Store::default()
        };
    }
    store.last_pass = pass;
    // Another page of the visit was writing in: it has been shown.
    if let Some(running) = store.running.filter(|r| r.page != page) {
        println!("write-in: {} left unfinished", running.name);
        store.seen.push(running.page);
        store.running = None;
    }
    if store.running.is_none() && !store.seen.contains(&page) {
        println!("write-in: {name} begins, the text-draw sound wanted");
        store.running = Some(Running {
            page,
            name,
            began: now,
            letters: 0,
        });
    }
    if pressed && let Some(running) = store.running.take() {
        println!(
            "write-in: {} finished by a press at {:.2} s, the text-draw sound stopped",
            running.name,
            now - running.began
        );
        store.seen.push(running.page);
    }
    let out = match store.running {
        None => add(ui),
        Some(mut running) => {
            let elapsed = (now - running.began).max(0.0);
            let (out, letters) = paint(ui, add, glow, |letters| {
                (elapsed < seconds_for(letters)).then_some(elapsed)
            });
            if elapsed >= seconds_for(letters) {
                println!(
                    "write-in: {name} written, {letters} letters in {elapsed:.2} s, the text-draw sound stopped"
                );
                store.seen.push(page);
                store.running = None;
            } else {
                running.letters = letters;
                store.running = Some(running);
                context.request_repaint();
            }
            out
        }
    };
    context.data_mut(|d| d.insert_temp(key, store));
    out
}

/// **The text-draw sound's request**: the page whose letters are writing in,
/// if the last pass drew it. A pass that drew no such page (the screen was
/// left, another opened) withdraws it, as do the text being written, a
/// press, and a page held still.
#[must_use]
pub fn sounding(context: &egui::Context) -> Option<egui::Id> {
    let store = context.data(|d| d.get_temp::<Store>(egui::Id::new(STORE)))?;
    let running = store.running?;
    // Asked between passes, the last pass is one behind the count.
    (store.last_pass + 1 >= context.cumulative_pass_nr()).then_some(running.page)
}

/// Whether a page is writing in: the text-draw sound's request.
#[cfg(test)]
pub fn writing(context: &egui::Context) -> bool {
    context
        .data(|d| d.get_temp::<Store>(egui::Id::new(STORE)))
        .is_some_and(|s| s.running.is_some())
}

/// **A press that finishes the text**: a button, a key (a pad's buttons
/// arrive as keys) or a scroll. A pointer moving over the page does not.
/// The debrief's count finishes on the same presses
/// ([`crate::count_up`]).
pub(crate) fn finishes(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::PointerButton { pressed: true, .. }
            | egui::Event::Key { pressed: true, .. }
            | egui::Event::MouseWheel { .. }
            | egui::Event::Touch {
                phase: egui::TouchPhase::Start,
                ..
            }
    )
}

/// Draw `add`, then colour the letters of the text it painted as they stand
/// `at(letters)` seconds in (`None`: leave them as drawn), lit as they
/// arrive or not (`glow`). Answers what `add` did and how many letters it
/// painted.
fn paint<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
    glow: bool,
    at: impl FnOnce(usize) -> Option<f64>,
) -> (R, usize) {
    let layer = ui.layer_id();
    let context = ui.ctx().clone();
    let next = |context: &egui::Context| {
        context.graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0))
    };
    let first = next(&context);
    let out = add(ui);
    let end = next(&context);
    let letters = context.graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let letters: usize = list
            .all_entries()
            .skip(first)
            .take(end.saturating_sub(first))
            .map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.rows.iter().map(|r| r.glyphs.len()).sum(),
                _ => 0,
            })
            .sum();
        if let Some(elapsed) = at(letters) {
            let reached = elapsed * LETTERS_PER_SECOND;
            let mut index = 0;
            for shape in first..end {
                list.mutate_shape(egui::layers::ShapeIdx(shape), |clipped| {
                    if let egui::Shape::Text(text) = &mut clipped.shape {
                        colour_letters(text, &mut index, reached, glow);
                    }
                });
            }
        }
        letters
    });
    (out, letters)
}

/// Colour each letter of `text` for `reached` letters written, counting on
/// from `index`. Only the letters' own vertices change; the galley's layout
/// is untouched.
fn colour_letters(text: &mut TextShape, index: &mut usize, reached: f64, glow: bool) {
    let overridden = text.override_text_color.take();
    let fallback = text.fallback_color;
    let galley = Arc::make_mut(&mut text.galley);
    for placed in &mut galley.rows {
        let row = Arc::make_mut(&mut placed.row);
        let range = row.visuals.glyph_vertex_range.clone();
        let mut vertex = range.start;
        for glyph in &row.glyphs {
            let letter = *index;
            *index += 1;
            // A space has no quad but takes its turn.
            if glyph.uv_rect.is_nothing() {
                continue;
            }
            if vertex + 4 > range.end {
                break;
            }
            for v in &mut row.visuals.mesh.vertices[vertex..vertex + 4] {
                let own = overridden.unwrap_or(if v.color == Color32::PLACEHOLDER {
                    fallback
                } else {
                    v.color
                });
                v.color = letter_colour(own, letter, reached, glow);
            }
            vertex += 4;
        }
    }
}

/// **A letter's colour**: unseen before it is reached, then bright, cooling
/// to `own` over [`COOLING_SECONDS`]; with no `glow`, `own` at once.
fn letter_colour(own: Color32, letter: usize, reached: f64, glow: bool) -> Color32 {
    if letter as f64 >= reached {
        return Color32::TRANSPARENT;
    }
    if !glow {
        return own;
    }
    let age = (reached - letter as f64) / LETTERS_PER_SECOND;
    let cooled = (age / COOLING_SECONDS).min(1.0) as f32;
    let glow = (1.0 - cooled).powi(2) * HOT;
    // Premultiplied: white at the letter's own alpha.
    let white = own.a();
    let mix = |c: u8| {
        let c = f32::from(c);
        (c + (f32::from(white) - c) * glow).round() as u8
    };
    Color32::from_rgba_premultiplied(mix(own.r()), mix(own.g()), mix(own.b()), own.a())
}

#[cfg(test)]
mod tests;
