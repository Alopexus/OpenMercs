//! **Why a net game could not start, or ended early, told in a window**
//! (the multiplayer gaps' item 8): a refusal, a server that cannot be
//! reached, a map missing beside the archive, or the connection lost in the
//! match. Started from a shortcut, the console is not seen; this window is.
//! It waits for Enter, Escape or its close button.
//!
//! Drawn on the CPU (`softbuffer`, as the software renderer's window is) in
//! the shell's face, so it needs no device: it opens when the GPU's never
//! did. Under a self-test (`MERCS_WINDOW_SHOT` and `MERCS_RENDER_OUT` set)
//! it writes what it shows to `notice.png` there and closes itself.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::net_diagnosis::{Diagnosis, Phase, Reason};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// What the window says: a heading and its paragraphs, and beside the
/// words what failed as a program reads it ([`Diagnosis`], item 22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub title: String,
    pub lines: Vec<String>,
    /// The step that failed and why, set where the failure was detected.
    /// `None` for a notice that is not a failed join.
    pub diagnosis: Option<Diagnosis>,
}

impl Notice {
    pub(crate) fn new(title: &str, lines: impl IntoIterator<Item = String>) -> Self {
        Self {
            title: title.to_owned(),
            lines: lines.into_iter().filter(|l| !l.trim().is_empty()).collect(),
            diagnosis: None,
        }
    }

    /// The same notice, diagnosed.
    #[must_use]
    pub(crate) fn because(mut self, phase: Phase, reason: Reason) -> Self {
        self.diagnosis = Some(Diagnosis::new(phase, reason));
        self
    }

    /// The same notice, with how long the attempt had run. A notice with
    /// no diagnosis is given the unknown one of `phase` first.
    #[must_use]
    pub(crate) fn timed(mut self, phase: Phase, elapsed: Duration) -> Self {
        let diagnosis = self
            .diagnosis
            .unwrap_or_else(|| Diagnosis::new(phase, Reason::Unknown));
        self.diagnosis = Some(diagnosis.after(elapsed));
        self
    }

    /// What failed, as the page and this window both say it under the
    /// paragraphs: the step, and the diagnosis's code.
    pub(crate) fn step_line(&self) -> Option<String> {
        self.diagnosis.map(|d| {
            format!(
                "Failed while: {} [{}]",
                d.phase.said().to_lowercase(),
                d.code()
            )
        })
    }

    /// The console's line for the same notice: the heading, a colon, the
    /// paragraphs, and the diagnosis's code and first advice.
    pub(crate) fn console(&self) -> String {
        let mut line = format!("{}: {}", self.title, self.lines.join(" "));
        if let Some(diagnosis) = &self.diagnosis {
            line.push_str(&format!(" [{}]", diagnosis.code()));
            if let Some(first) = diagnosis.advice(false).first() {
                line.push_str(&format!(" Next: {first}"));
            }
        }
        line
    }
}

/// Any failure before the match: a heading that says so over its reason.
impl From<String> for Notice {
    fn from(reason: String) -> Self {
        Self::new("Could not join the match", [reason])
    }
}

impl From<&str> for Notice {
    fn from(reason: &str) -> Self {
        Self::from(reason.to_owned())
    }
}

/// The window's size, logical pixels.
const WIDTH: f64 = 760.0;
const HEIGHT: f64 = 340.0;
const MARGIN: f32 = 32.0;
const TITLE_PX: f32 = 34.0;
const TEXT_PX: f32 = 22.0;
const BACKGROUND: [u8; 3] = [0x14, 0x16, 0x18];
const TITLE_COLOUR: [u8; 3] = [0xf0, 0xb0, 0x40];
const TEXT_COLOUR: [u8; 3] = [0xe0, 0xe0, 0xd8];
const HINT_COLOUR: [u8; 3] = [0x90, 0x90, 0x88];
const DIAGNOSIS_PX: f32 = 17.0;
const HINT: &str = "Enter or Esc closes this window.";
/// How long a self-test leaves the window up after its shot.
const SHOT_HOLD: Duration = Duration::from_millis(1_500);

/// **Show `notice` until the player closes it**, on `event_loop` (winit
/// makes one per process: the net game's, before or after its own window).
pub(crate) fn show(event_loop: &mut EventLoop<()>, notice: &Notice) {
    use crate::RunOnScreen;
    let shot = std::env::var_os("MERCS_WINDOW_SHOT")
        .and(std::env::var_os("MERCS_RENDER_OUT"))
        .map(|dir| PathBuf::from(dir).join("notice.png"));
    let mut app = NoticeApp {
        notice: notice.clone(),
        window: None,
        surface: None,
        shot,
        shot_at: None,
    };
    if let Err(error) = event_loop.run_app_on_screen(&mut app) {
        eprintln!("net: the notice's window: {error}");
    }
}

struct NoticeApp {
    notice: Notice,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    /// A self-test's shot, written at the first frame shown.
    shot: Option<PathBuf>,
    shot_at: Option<Instant>,
}

impl ApplicationHandler for NoticeApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(format!("OpenMercs: {}", self.notice.title))
            .with_inner_size(winit::dpi::LogicalSize::new(
                WIDTH,
                height_for(&self.notice),
            ))
            .with_resizable(false);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                eprintln!("net: the notice's window: {error}");
                event_loop.exit();
                return;
            }
        };
        let surface = softbuffer::Context::new(window.clone())
            .and_then(|context| softbuffer::Surface::new(&context, window.clone()));
        match surface {
            Ok(surface) => self.surface = Some(surface),
            Err(error) => {
                eprintln!("net: the notice's surface: {error}");
                event_loop.exit();
                return;
            }
        }
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Android's back closes the notice, as `Escape` does.
        #[cfg(target_os = "android")]
        let event = crate::android::back_as_escape(event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Enter | NamedKey::Escape),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(at) = self.shot_at {
            if at.elapsed() >= SHOT_HOLD {
                event_loop.exit();
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(at + SHOT_HOLD));
            }
        }
    }
}

impl NoticeApp {
    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else {
            return;
        };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        let pixels = render(&self.notice, w.get(), h.get(), window.scale_factor() as f32);
        if surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = surface.buffer_mut() else {
            return;
        };
        for (out, rgb) in buffer.iter_mut().zip(pixels.chunks_exact(3)) {
            *out = u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2]);
        }
        let _ = buffer.present();
        if let Some(path) = self.shot.take() {
            match image::RgbImage::from_raw(w.get(), h.get(), pixels).map(|image| image.save(&path))
            {
                Some(Ok(())) => println!("net: the notice shown, {}", path.display()),
                _ => eprintln!("net: the notice's shot {} not written", path.display()),
            }
            self.shot_at = Some(Instant::now());
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + SHOT_HOLD));
        }
    }
}

/// **The notice drawn** into a `width` by `height` RGB frame at `scale`
/// device pixels to the logical pixel: the heading, each paragraph wrapped
/// to the width, and the closing hint at the foot.
pub(crate) fn render(notice: &Notice, width: u32, height: u32, scale: f32) -> Vec<u8> {
    let font = FontRef::try_from_slice(crate::instrument::FACE).expect("the shell's font parses");
    let mut frame = Frame {
        pixels: BACKGROUND.repeat((width * height) as usize),
        width,
        height,
    };
    let margin = MARGIN * scale;
    let (lines, _) = laid(notice, &font, width as f32, scale);
    for line in &lines {
        frame.text(&font, line.px, margin, line.y, &line.text, line.colour);
    }
    let foot = height as f32 - margin * 0.75;
    frame.text(&font, TEXT_PX * scale, margin, foot, HINT, HINT_COLOUR);
    frame.pixels
}

/// One line of the notice as it is drawn: its size, its baseline, its
/// words and its colour.
struct Laid {
    px: f32,
    y: f32,
    text: String,
    colour: [u8; 3],
}

/// **The notice laid out** in a window `width` wide: the heading, each
/// paragraph wrapped to the width, and under them the diagnosis as the
/// MULTIPLAYER page gives it (the step that failed, then what to try;
/// smaller, so a refusal's own words lead). With the lines, the baseline
/// of the last.
fn laid(notice: &Notice, font: &FontRef, width: f32, scale: f32) -> (Vec<Laid>, f32) {
    let margin = MARGIN * scale;
    let room = width - 2.0 * margin;
    let mut lines = Vec::new();
    let mut y = margin;
    let mut put = |px: f32, y: f32, text: String, colour: [u8; 3]| {
        lines.push(Laid {
            px,
            y,
            text,
            colour,
        });
    };
    for line in wrap(font, TITLE_PX * scale, &notice.title, room) {
        y += TITLE_PX * scale;
        put(TITLE_PX * scale, y, line, TITLE_COLOUR);
    }
    y += TEXT_PX * scale * 0.6;
    for paragraph in &notice.lines {
        y += TEXT_PX * scale * 0.4;
        for line in wrap(font, TEXT_PX * scale, paragraph, room) {
            y += TEXT_PX * scale * 1.2;
            put(TEXT_PX * scale, y, line, TEXT_COLOUR);
        }
    }
    if let Some(diagnosis) = &notice.diagnosis {
        let px = DIAGNOSIS_PX * scale;
        y += px * 0.8;
        let step = notice.step_line().unwrap_or_default();
        for paragraph in std::iter::once(step.as_str()).chain(diagnosis.advice(false)) {
            for line in wrap(font, px, paragraph, room) {
                y += px * 1.25;
                put(px, y, line, HINT_COLOUR);
            }
        }
    }
    (lines, y)
}

/// **The window's height for this notice**, logical pixels: [`HEIGHT`],
/// or as much more as its words and its diagnosis need to stay clear of
/// the closing hint at the foot.
pub(crate) fn height_for(notice: &Notice) -> f64 {
    let font = FontRef::try_from_slice(crate::instrument::FACE).expect("the shell's font parses");
    let (_, end) = laid(notice, &font, WIDTH as f32, 1.0);
    HEIGHT.max(f64::from(end + hint_room()).ceil())
}

/// What the foot keeps under the last line: a line's gap, the closing
/// hint and its margin.
fn hint_room() -> f32 {
    TEXT_PX * 0.8 + TEXT_PX * 1.2 + MARGIN * 0.75
}

struct Frame {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

impl Frame {
    /// `text` with its baseline at `y` from `x`, blended over the frame.
    fn text(&mut self, font: &FontRef, px: f32, x: f32, y: f32, text: &str, colour: [u8; 3]) {
        let scaled = font.as_scaled(PxScale::from(px));
        let mut pen = x;
        let mut last = None;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(before) = last {
                pen += scaled.kern(before, id);
            }
            let glyph = id.with_scale_and_position(px, ab_glyph::point(pen, y));
            pen += scaled.h_advance(id);
            last = Some(id);
            let Some(outline) = font.outline_glyph(glyph) else {
                continue;
            };
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i64 + i64::from(gx);
                let py = bounds.min.y as i64 + i64::from(gy);
                if px < 0 || py < 0 || px >= i64::from(self.width) || py >= i64::from(self.height) {
                    return;
                }
                let at = 3 * (py as usize * self.width as usize + px as usize);
                let a = coverage.clamp(0.0, 1.0);
                for (k, &c) in colour.iter().enumerate() {
                    let under = f32::from(self.pixels[at + k]);
                    self.pixels[at + k] = (under + (f32::from(c) - under) * a).round() as u8;
                }
            });
        }
    }
}

/// `text`'s width at `px`, kerned.
fn width_of(font: &FontRef, px: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(PxScale::from(px));
    let mut width = 0.0;
    let mut last = None;
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        if let Some(before) = last {
            width += scaled.kern(before, id);
        }
        width += scaled.h_advance(id);
        last = Some(id);
    }
    width
}

/// `text` broken at spaces into lines no wider than `room` (a word wider
/// than the room stands on a line of its own).
fn wrap(font: &FontRef, px: f32, text: &str, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let tried = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || width_of(font, px, &tried) <= room {
            line = tried;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> FontRef<'static> {
        FontRef::try_from_slice(crate::instrument::FACE).unwrap()
    }

    #[test]
    fn a_long_reason_wraps_within_the_window() {
        let font = face();
        let text = "Your MW2.PRJ differs from the server's: the two need the same game \
                    files (the 8-bit and 16-bit versions carry different archives).";
        let lines = wrap(&font, TEXT_PX, text, 300.0);
        assert!(lines.len() > 1, "{lines:?}");
        assert!(lines.iter().all(|l| width_of(&font, TEXT_PX, l) <= 300.0));
        assert_eq!(
            lines.join(" "),
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        );
    }

    #[test]
    fn the_notice_draws_its_words() {
        let notice = Notice::new(
            "Could not join the match",
            ["The server is full.".to_owned()],
        );
        let (w, h) = (WIDTH as u32, HEIGHT as u32);
        let pixels = render(&notice, w, h, 1.0);
        assert_eq!(pixels.len(), (w * h * 3) as usize);
        let lit = |colour: [u8; 3]| pixels.chunks_exact(3).filter(|p| *p == colour).count();
        // The heading's amber, the paragraph's white and the hint's grey
        // are each drawn somewhere; most of the window is the background.
        assert!(lit(TITLE_COLOUR) > 50, "the heading");
        assert!(lit(TEXT_COLOUR) > 50, "the paragraph");
        assert!(lit(HINT_COLOUR) > 50, "the hint");
        assert!(lit(BACKGROUND) > (w * h / 2) as usize);
    }

    /// **A diagnosed notice draws its diagnosis clear of the closing
    /// hint**: the window grows for it. The heading and paragraphs are
    /// where they were without one.
    #[test]
    fn a_diagnosis_is_drawn_under_the_words_and_above_the_hint() {
        use crate::net_diagnosis::{Phase, Reason};
        let plain = Notice::new(
            "Could not reach the server",
            ["Connecting to 127.0.0.1:47100: timed out.".to_owned()],
        );
        let diagnosed = plain.clone().because(Phase::Connecting, Reason::NoReply);
        assert_eq!(height_for(&plain), HEIGHT);
        let font = face();
        let (before, _) = laid(&plain, &font, WIDTH as f32, 1.0);
        let (after, end) = laid(&diagnosed, &font, WIDTH as f32, 1.0);
        assert!(after.len() > before.len() + 3, "the step and each advice");
        for (a, b) in before.iter().zip(&after) {
            assert_eq!((a.y, &a.text, a.px), (b.y, &b.text, b.px));
        }
        let step = &after[before.len()];
        assert_eq!(
            step.text,
            "Failed while: reaching the server [connecting/no-reply]"
        );
        assert!(
            after
                .iter()
                .any(|l| l.text.starts_with("Check with the host"))
        );
        assert!(
            after
                .iter()
                .all(|l| width_of(&font, l.px, &l.text) <= WIDTH as f32 - 2.0 * MARGIN)
        );
        // Drawn: the rows of the diagnosis hold its grey; the rows between
        // its last line and the hint hold nothing.
        let (w, h) = (WIDTH as u32, height_for(&diagnosed) as u32);
        let pixels = render(&diagnosed, w, h, 1.0);
        let row = |y: u32| &pixels[(y * w * 3) as usize..((y + 1) * w * 3) as usize];
        let grey = |y: u32| row(y).chunks_exact(3).any(|p| p == HINT_COLOUR);
        let empty = |y: u32| row(y).chunks_exact(3).all(|p| p == BACKGROUND);
        let first = (step.y - DIAGNOSIS_PX) as u32;
        assert!((first..end as u32).any(grey), "the diagnosis drawn");
        let hint_top = (h as f32 - MARGIN * 0.75 - TEXT_PX * 1.1) as u32;
        let below = end as u32 + (DIAGNOSIS_PX * 0.5) as u32;
        assert!(below < hint_top, "{below} and the hint at {hint_top}");
        assert!((below..hint_top).all(empty), "nothing over the hint");
        assert!((hint_top..h).any(grey), "the hint");
    }

    #[test]
    fn an_empty_paragraph_is_left_out() {
        let notice = Notice::new("T", ["a".to_owned(), " ".to_owned(), String::new()]);
        assert_eq!(notice.lines, ["a"]);
        assert_eq!(notice.console(), "T: a");
    }
}
