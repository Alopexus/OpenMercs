//! **The credits roll** ([`mercs_shell::credits`] has its words, and
//! `mercs_shell::shell::Cinematic::Credits` says when it plays): the shell's
//! faces on black, rising evenly to the remade Opening Cinematic, the last
//! line gone as the track ends. ADR 0339.
//!
//! It goes by time and never by frames, and it always ends: with no track,
//! no output device or a device that dies on the way it rolls in silence for
//! the same time. Any key, click, tap or pad button asks "Press again to
//! skip", and one more while that stands leaves.
use crate::{branding, music::Music, ui};
use egui::{Align, Align2, Color32, Rect, pos2, vec2};
use mercs_shell::credits::Entry;
use mercs_shell::theme::{TypeStyle, palette, type_ramp};
use std::time::Instant;

/// The roll's length where the track does not open: the track's own.
const SILENT_SECONDS: f32 = 163.2;
/// How long "Press again to skip" stands.
const ASK_SECONDS: f32 = 3.0;
/// The picture's and the track's way out after a skip.
const LEAVE_SECONDS: f32 = 0.5;
/// The first picture's way in.
const ARRIVE_SECONDS: f32 = 1.5;
/// The longest step taken at once: a window hidden for a minute comes back
/// to the line it left, or to where its track has got to.
const LONGEST_STEP: f32 = 0.5;

pub struct Roll {
    last: Instant,
    /// Seconds into the roll, and its length.
    at: f32,
    length: f32,
    /// The track's place when last asked, to tell one that plays from one
    /// that has stopped.
    heard: Option<f32>,
    /// What is left of the question, and of the way out once it is answered.
    asking: f32,
    leaving: Option<f32>,
}

impl Roll {
    /// Begin, and the track with it.
    pub fn start(music: &mut Music) -> Self {
        Self::of(music.start_credits().unwrap_or(SILENT_SECONDS))
    }

    fn of(length: f32) -> Self {
        Self {
            last: Instant::now(),
            at: 0.0,
            length: length.max(1.0),
            heard: None,
            asking: 0.0,
            leaving: None,
        }
    }

    /// One drawn frame's time, on the wall's clock and the track's.
    pub fn step(&mut self, music: &mut Music) {
        let now = Instant::now();
        let seconds = now.saturating_duration_since(self.last).as_secs_f32();
        self.last = now;
        let was_leaving = self.leaving.is_some();
        self.advance(seconds, music.credits_position());
        if self.leaving.is_some() && !was_leaving {
            music.leave_credits(LEAVE_SECONDS);
        }
        music.feed_credits();
    }

    /// The roll keeps its own even time and leans on the track's while that
    /// moves, so the last line and the last note leave together; a track that
    /// has stopped, or never came, holds nothing up.
    fn advance(&mut self, seconds: f32, heard: Option<f32>) {
        let seconds = seconds.clamp(0.0, LONGEST_STEP);
        self.at += seconds;
        if let (Some(before), Some(now)) = (self.heard, heard)
            && now > before
        {
            let apart = now - self.at;
            self.at += if apart.abs() > LONGEST_STEP {
                apart
            } else {
                apart * seconds.min(1.0)
            };
        }
        self.heard = heard;
        self.asking = (self.asking - seconds).max(0.0);
        if let Some(left) = &mut self.leaving {
            *left -= seconds;
        }
    }

    /// A key, a click, a tap or a button: the question, or its answer.
    pub fn press(&mut self) {
        if self.leaving.is_some() {
            return;
        }
        if self.asking > 0.0 {
            self.leaving = Some(LEAVE_SECONDS);
        } else {
            self.asking = ASK_SECONDS;
        }
    }

    /// Where it is, for the self-test's record.
    #[must_use]
    pub fn place(&self) -> String {
        format!("{:.2} of {:.1} s", self.at, self.length)
    }

    /// Whether it has been skipped or has run its length.
    #[must_use]
    pub fn over(&self) -> bool {
        self.at >= self.length || self.leaving.is_some_and(|left| left <= 0.0)
    }

    /// Read the frame's presses, and draw over the whole screen.
    pub fn show(&mut self, context: &egui::Context) {
        let pressed = context.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        pressed: true,
                        repeat: false,
                        ..
                    } | egui::Event::PointerButton { pressed: true, .. }
                )
            })
        });
        if pressed {
            self.press();
        }
        let shown = (self.at / ARRIVE_SECONDS).min(1.0)
            * self
                .leaving
                .map_or(1.0, |left| (left / LEAVE_SECONDS).clamp(0.0, 1.0));
        draw(context, self.at / self.length, shown);
        if self.asking > 0.0 && self.leaving.is_none() {
            ask(context, (self.asking / 0.4).min(1.0));
        }
        context.request_repaint();
    }
}

/// How one entry is set: its style, its colour, capitals or as written, and
/// the space over it, in pixels at 1080 lines.
struct Setting {
    style: TypeStyle,
    ink: mercs_shell::theme::Colour,
    capitals: bool,
    above: f32,
}

const fn sized(style: TypeStyle, size: f32) -> TypeStyle {
    TypeStyle {
        line: style.line * size / style.size,
        size,
        ..style
    }
}

/// The entry's setting after `before`.
fn setting(entry: Entry, before: Option<Entry>) -> Setting {
    use Entry as E;
    let set = |style, ink, above| Setting {
        style,
        ink,
        capitals: false,
        above,
    };
    match entry {
        E::Wordmark => set(type_ramp::HEADLINE, palette::TEXT_TITLE, 0.0),
        E::Lead(_) => set(type_ramp::HEADLINE, palette::TEXT_TITLE, 120.0),
        E::Line(_) => set(sized(type_ramp::BODY_READ, 26.0), palette::TEXT_BODY, 16.0),
        E::Heading(_) => Setting {
            capitals: true,
            ..set(sized(type_ramp::SECTION_LABEL, 34.0), palette::AMBER, 240.0)
        },
        E::Under(_) => set(sized(type_ramp::BODY, 24.0), palette::TEXT_MUTED, 12.0),
        E::LeadName(_) => set(
            sized(type_ramp::SCREEN_TITLE, 64.0),
            palette::TEXT_TITLE,
            if matches!(before, Some(E::LeadName(_))) {
                28.0
            } else {
                72.0
            },
        ),
        E::Name(_) => set(
            sized(type_ramp::TAB, 42.0),
            palette::TEXT,
            if matches!(before, Some(E::Name(_))) {
                32.0
            } else {
                72.0
            },
        ),
        E::Thanks(_) => set(sized(type_ramp::BODY_READ, 32.0), palette::TEXT_BODY, 280.0),
        // A moment to itself: nothing else near it as it crosses the middle.
        E::LastThanks(_) => set(sized(type_ramp::HEADLINE, 56.0), palette::TEXT_TITLE, 380.0),
        E::Rights(_) => set(sized(type_ramp::BODY, 20.0), palette::TEXT_MUTED, 460.0),
    }
}

/// The wordmark's width and the text's widest measure, at 1080 lines.
const WORDMARK_WIDTH: f32 = 920.0;
const MEASURE: f32 = 1100.0;

/// The roll with `along` of it gone (0 to 1), at `shown` of its light: the
/// wordmark starts at the screen's middle, and at 1 the last line has left
/// over the top.
fn draw(context: &egui::Context, along: f32, shown: f32) {
    let screen = context.screen_rect();
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("credits"),
    ));
    painter.rect_filled(screen, 0.0, Color32::BLACK);
    let touch = ui::touch::kit::fitted(context);
    // The touch frame is 440 points high and held in the hand: larger there.
    let unit = (screen.height() / if touch { 780.0 } else { 1080.0 })
        .min(screen.width() / (MEASURE * 1.06));
    let smallest = if touch { 13.0 } else { 0.0 };
    let whole = |y: f32| {
        let scale = context.pixels_per_point();
        (y * scale).round() / scale
    };

    enum Drawn {
        Mark(egui::TextureId, Rect, egui::Vec2),
        Text(std::sync::Arc<egui::Galley>, Color32),
    }
    let mut placed = Vec::new();
    let (mut y, mut before) = (0.0, None);
    for entry in mercs_shell::credits::roll() {
        let how = setting(entry, before);
        let (drawn, height) = match entry {
            Entry::Wordmark => {
                // A picture that does not decode leaves its place to the name.
                match branding::wordmark_lettering(context) {
                    Some((texture, uv, size)) => {
                        let width = WORDMARK_WIDTH * unit;
                        let size = vec2(width, width * size.y / size.x);
                        (Drawn::Mark(texture.id(), uv, size), size.y)
                    }
                    None => text(&painter, "OpenMercs", &how, unit, smallest),
                }
            }
            Entry::Lead(words)
            | Entry::Line(words)
            | Entry::Heading(words)
            | Entry::Under(words)
            | Entry::LeadName(words)
            | Entry::Name(words)
            | Entry::Thanks(words)
            | Entry::LastThanks(words)
            | Entry::Rights(words) => text(&painter, words, &how, unit, smallest),
        };
        y += how.above * unit;
        placed.push((y, height, drawn));
        y += height;
        before = Some(entry);
    }
    let total = y;
    let first = placed.first().map_or(0.0, |(_, height, _)| height * 0.5);
    let start = screen.center().y - first;
    let top = start - along.clamp(0.0, 1.0) * (start - screen.top() + total);

    fn text(
        painter: &egui::Painter,
        words: &str,
        how: &Setting,
        unit: f32,
        smallest: f32,
    ) -> (Drawn, f32) {
        let words = if how.capitals {
            words.to_uppercase()
        } else {
            words.to_owned()
        };
        let size = (how.style.size * unit).max(smallest);
        let ink = ui::touch::kit::colour(how.ink);
        let mut job = egui::text::LayoutJob::single_section(
            words,
            egui::TextFormat {
                font_id: ui::font_id(&TypeStyle { size, ..how.style }),
                extra_letter_spacing: how.style.tracking * size,
                line_height: Some(how.style.line * size / how.style.size),
                color: ink,
                ..Default::default()
            },
        );
        job.halign = Align::Center;
        job.wrap.max_width = MEASURE * unit;
        let galley = painter.layout_job(job);
        let height = galley.size().y;
        (Drawn::Text(galley, ink), height)
    }

    // The lines come out of the dark at the foot and go back into it at the
    // head; the wordmark at the screen's middle is clear of both.
    let edge = 110.0 * unit;
    for (y, height, drawn) in placed {
        let y = whole(top + y);
        if y > screen.bottom() || y + height < screen.top() {
            continue;
        }
        let middle = y + height * 0.5;
        let near = (middle - screen.top()).min(screen.bottom() - middle);
        let light = shown * (near / edge).clamp(0.0, 1.0);
        match drawn {
            Drawn::Mark(texture, uv, size) => {
                let at = pos2(whole(screen.center().x - size.x * 0.5), y);
                painter.image(
                    texture,
                    Rect::from_min_size(at, size),
                    uv,
                    Color32::WHITE.gamma_multiply(light),
                );
            }
            Drawn::Text(galley, ink) => {
                painter.galley_with_override_text_color(
                    pos2(whole(screen.center().x), y),
                    galley,
                    ink.gamma_multiply(light),
                );
            }
        }
    }
}

/// "Press again to skip", in the lower right corner, clear of the names.
fn ask(context: &egui::Context, shown: f32) {
    let screen = context.screen_rect();
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("credits-ask"),
    ));
    let unit = (screen.height() / 1080.0).max(0.8);
    let font = ui::font_id(&TypeStyle {
        size: 28.0 * unit,
        ..type_ramp::BUTTON
    });
    let ink = ui::touch::kit::colour(palette::AMBER_BRIGHT).gamma_multiply(shown);
    let galley = painter.layout_no_wrap("Press again to skip".to_owned(), font, ink);
    let at = Align2::RIGHT_BOTTOM.anchor_size(
        screen.right_bottom() - vec2(64.0, 48.0) * unit,
        galley.size(),
    );
    painter.rect_filled(
        at.expand2(vec2(20.0, 10.0) * unit),
        0.0,
        Color32::from_black_alpha((230.0 * shown) as u8),
    );
    painter.galley(at.min, galley, ink);
}

#[cfg(test)]
mod tests;
