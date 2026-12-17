// **Layout B's parts** (item 31): the panel, type, chips, buttons and rows of
// the approved boards (`docs/design/instant-action` in the planning
// repository: `IAB`, `Lab`, `Net` and the component sheet `Spec`), shared by
// the Instant Action page, its selector, the MechLab working copy and the
// multiplayer page.
//
// **Every measure a caller gives is a board pixel.** The boards are drawn at
// 960 x 600 and the shell lays out on the token sheet's 1080-line frame, so
// one board pixel is 1.8 points on the desktop; on the touch frame (960 x
// 440) it is one unit. [`B`] carries that scale and nothing else does. The
// first build of these pages gave the boards' numbers as points and came out
// at 60 % of the design, which is what the owner rejected.
//
// **A page draws its main content first and says which control takes the
// first focus** (`menu_pages::claim_focus`). The pad's first step and the
// keys' Tab go by the order controls are made in, so the lists come before
// the buttons under the preview: made the other way round, the pad's walk
// never reached a game's star.

use super::*;
use std::sync::Arc;

/// The board's scale on this host: points to one board pixel, and whether
/// the host lays out on the touch frame (the boards' touch sizes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct B {
    pub u: f32,
    pub touch: bool,
}

impl B {
    pub fn of(context: &egui::Context) -> Self {
        let touch = ui::touch::kit::fitted(context);
        Self {
            // The board is 600 high and the shell's frame 1080 points, so
            // 1.8; read from the screen, so a host laid out on another
            // frame (a test's) still fits the board to its height.
            u: if touch {
                1.0
            } else {
                context.screen_rect().height() / 600.0
            },
            touch,
        }
    }
    /// Board pixels as points.
    pub fn px(self, v: f32) -> f32 {
        v * self.u
    }
    /// One of two board values: the desktop's or the touch frame's.
    pub fn pick(self, desktop: f32, touch: f32) -> f32 {
        self.px(if self.touch { touch } else { desktop })
    }
}

/// The boards' colours that the theme has no name for.
pub(super) mod tone {
    use egui::Color32;
    pub const GREEN: Color32 = Color32::from_rgb(0x8F, 0xD1, 0x6A);
    pub const GREEN_INK: Color32 = Color32::from_rgb(0xA8, 0xE0, 0x8A);
    pub const RED: Color32 = Color32::from_rgb(0xE0, 0x39, 0x2B);
    pub const RED_INK: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x7A);
    pub const BLUE: Color32 = Color32::from_rgb(0x7F, 0xB4, 0xFF);
    pub const AMBER_MID: Color32 = Color32::from_rgb(0xD9, 0xA4, 0x41);
    pub const FIELD: Color32 = Color32::from_rgb(0x15, 0x16, 0x1A);
    pub const DIALOG: Color32 = Color32::from_rgb(0x0E, 0x0F, 0x12);
    /// White at `a` of 1, as the boards' `rgba(255,255,255,a)`.
    pub fn white(a: f32) -> Color32 {
        Color32::from_white_alpha((a * 255.0).round() as u8)
    }
    /// The panel's near-black at `a`.
    pub fn ink(a: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(6, 6, 8, (a * 255.0).round() as u8)
    }
    pub fn black(a: f32) -> Color32 {
        Color32::from_black_alpha((a * 255.0).round() as u8)
    }
    /// The amber at `a`.
    pub fn amber(a: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(0xF2, 0xB2, 0x33, (a * 255.0).round() as u8)
    }
    pub fn red(a: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(0xFF, 0x6B, 0x5B, (a * 255.0).round() as u8)
    }
}

/// The boards' three families at the weights they use: Barlow Condensed
/// (headings, names, buttons), Barlow (sentences) and IBM Plex Mono (data).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Face {
    C7,
    C6,
    B4,
    B5,
    M4,
    M5,
}

impl Face {
    fn family(self) -> &'static str {
        match self {
            Self::C7 => "condensed-700",
            Self::C6 => "condensed-600",
            Self::B4 => "body-400",
            Self::B5 => "body-500",
            Self::M4 => "mono-400",
            Self::M5 => "mono-500",
        }
    }
}

fn job(b: B, words: &str, face: Face, size: f32, tracking: f32) -> egui::text::LayoutJob {
    let size = b.px(size);
    egui::text::LayoutJob::single_section(
        words.to_owned(),
        egui::TextFormat {
            font_id: egui::FontId::new(size, egui::FontFamily::Name(face.family().into())),
            extra_letter_spacing: tracking * size,
            color: egui::Color32::PLACEHOLDER,
            ..Default::default()
        },
    )
}

/// One line at a board size, with `tracking` in em. With a `width` (points)
/// it ends in an ellipsis where it would run past it.
pub(super) fn text(
    painter: &egui::Painter,
    b: B,
    words: &str,
    face: Face,
    size: f32,
    tracking: f32,
    width: Option<f32>,
) -> Arc<egui::Galley> {
    let mut job = job(b, words, face, size, tracking);
    match width {
        Some(width) => {
            job.wrap.max_width = width.max(1.0);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('\u{2026}');
        }
        None => job.wrap.max_width = f32::INFINITY,
    }
    painter.layout_job(job)
}

/// A paragraph wrapped to `width` points, at most `rows` lines, with the
/// board's line height (a multiple of the size).
#[allow(clippy::too_many_arguments)]
pub(super) fn paragraph(
    painter: &egui::Painter,
    b: B,
    words: &str,
    face: Face,
    size: f32,
    line: f32,
    width: f32,
    rows: usize,
) -> Arc<egui::Galley> {
    let mut job = job(b, words, face, size, 0.0);
    job.sections[0].format.line_height = Some(b.px(size * line));
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = rows.max(1);
    job.wrap.overflow_character = Some('\u{2026}');
    painter.layout_job(job)
}

/// Paint a line with its left edge at `x`, centred on `cy`; answers its
/// right edge.
pub(super) fn left(
    painter: &egui::Painter,
    x: f32,
    cy: f32,
    galley: Arc<egui::Galley>,
    colour: egui::Color32,
) -> f32 {
    let size = galley.size();
    painter.galley(egui::pos2(x, cy - size.y * 0.5), galley, colour);
    x + size.x
}

/// Paint a line with its right edge at `x`, centred on `cy`; answers its
/// left edge.
pub(super) fn right(
    painter: &egui::Painter,
    x: f32,
    cy: f32,
    galley: Arc<egui::Galley>,
    colour: egui::Color32,
) -> f32 {
    let size = galley.size();
    painter.galley(egui::pos2(x - size.x, cy - size.y * 0.5), galley, colour);
    x - size.x
}

/// **Words over the live Mech**, their top left at `at`: the same words in
/// black a board pixel to each side below them first, so they read over the
/// Mech's own colours with no panel behind them.
pub(super) fn over(
    painter: &egui::Painter,
    b: B,
    at: egui::Pos2,
    galley: Arc<egui::Galley>,
    colour: egui::Color32,
) {
    let px = b.px(1.0).max(1.0);
    for by in [
        egui::vec2(px, px),
        egui::vec2(-px, px),
        egui::vec2(0.0, 1.5 * px),
    ] {
        painter.galley_with_override_text_color(at + by, galley.clone(), tone::black(0.8));
    }
    painter.galley(at, galley, colour);
}

pub(super) fn centred(
    painter: &egui::Painter,
    at: egui::Pos2,
    galley: Arc<egui::Galley>,
    colour: egui::Color32,
) {
    painter.galley(at - galley.size() * 0.5, galley, colour);
}

/// A one-pixel line inside `rect`'s edge.
pub(super) fn outline(
    painter: &egui::Painter,
    rect: egui::Rect,
    width: f32,
    colour: egui::Color32,
) {
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(width, colour),
        egui::StrokeKind::Inside,
    );
}

/// A dashed line inside `rect`'s edge, as the boards' dashed borders.
pub(super) fn dashed(painter: &egui::Painter, b: B, rect: egui::Rect, colour: egui::Color32) {
    let r = rect.shrink(0.5);
    let stroke = egui::Stroke::new(1.0_f32.max(b.u * 0.6), colour);
    let (dash, gap) = (b.px(3.0), b.px(2.5));
    for side in [
        [r.left_top(), r.right_top()],
        [r.right_top(), r.right_bottom()],
        [r.right_bottom(), r.left_bottom()],
        [r.left_bottom(), r.left_top()],
    ] {
        painter.extend(egui::Shape::dashed_line(&side, stroke, dash, gap));
    }
}

/// **The page's panel**: near-black glass, a hairline, and the amber bar
/// 260 wide on its top edge.
pub(super) fn panel(painter: &egui::Painter, b: B, rect: egui::Rect) {
    painter.rect_filled(rect, 0.0, tone::ink(0.80));
    outline(painter, rect, 1.0, tone::white(0.14));
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(b.px(260.0), b.px(2.0).max(2.0))),
        0.0,
        colour(palette::AMBER),
    );
}

/// A boxed sub-panel: the mission, the seat, a lab column.
pub(super) fn boxed(
    painter: &egui::Painter,
    rect: egui::Rect,
    fill: egui::Color32,
    edge: egui::Color32,
) {
    painter.rect_filled(rect, 0.0, fill);
    outline(painter, rect, 1.0, edge);
}

/// The rule above a footer.
pub(super) fn rule(painter: &egui::Painter, left: f32, right: f32, y: f32) {
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(left, y), egui::pos2(right, y + 1.0)),
        0.0,
        tone::white(0.12),
    );
}

/// The search glass: a ring and a handle, `size` board pixels across.
pub(super) fn magnifier(
    painter: &egui::Painter,
    b: B,
    centre: egui::Pos2,
    size: f32,
    colour: egui::Color32,
) {
    let k = b.px(size) / 12.0;
    let stroke = egui::Stroke::new(1.6 * k, colour);
    let ring = centre + egui::vec2(-1.0, -1.0) * k;
    painter.circle_stroke(ring, 3.6 * k, stroke);
    painter.line_segment(
        [
            centre + egui::vec2(1.7, 1.7) * k,
            centre + egui::vec2(5.0, 5.0) * k,
        ],
        stroke,
    );
}

/// A small label that is not pressed: a slot's name, a state, a row's tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tag {
    /// Solid amber, dark words: the slot shown.
    Solid,
    /// Dashed amber: not yet chosen, not yet sent.
    Dashed,
    /// Green line: edited, accepted, saved.
    Green,
    /// Amber line: current, waiting for you.
    Amber,
    /// Grey line: a plain state.
    Line,
    /// Red line: lost, missing, removed.
    Red,
}

/// Paint a tag with its left-top at `at`; answers its rectangle. `pad` is
/// the board's vertical and horizontal padding around a `size` line.
pub(super) fn tag(
    painter: &egui::Painter,
    b: B,
    at: egui::Pos2,
    words: &str,
    kind: Tag,
    size: f32,
    pad: (f32, f32),
) -> egui::Rect {
    let face = if kind == Tag::Solid {
        Face::C7
    } else {
        Face::C6
    };
    let galley = text(painter, b, words, face, size, 0.12, None);
    let rect = egui::Rect::from_min_size(
        at,
        egui::vec2(
            galley.size().x + 2.0 * b.px(pad.1),
            b.px(size) + 2.0 * b.px(pad.0),
        ),
    );
    let ink = match kind {
        Tag::Solid => {
            painter.rect_filled(rect, 0.0, colour(palette::AMBER));
            colour(palette::ON_AMBER)
        }
        Tag::Dashed => {
            dashed(painter, b, rect, colour(palette::AMBER_DIM));
            tone::AMBER_MID
        }
        Tag::Green => {
            outline(painter, rect, 1.0, tone::GREEN);
            tone::GREEN_INK
        }
        Tag::Amber => {
            outline(painter, rect, 1.0, colour(palette::AMBER));
            colour(palette::AMBER_BRIGHT)
        }
        Tag::Line => {
            outline(painter, rect, 1.0, tone::white(0.2));
            colour(palette::TEXT_BODY)
        }
        Tag::Red => {
            outline(painter, rect, 1.0, tone::red(0.6));
            tone::RED_INK
        }
    };
    centred(painter, rect.center(), galley, ink);
    rect
}

/// The width [`tag`] will take.
pub(super) fn tag_width(
    painter: &egui::Painter,
    b: B,
    words: &str,
    kind: Tag,
    size: f32,
    pad: f32,
) -> f32 {
    let face = if kind == Tag::Solid {
        Face::C7
    } else {
        Face::C6
    };
    text(painter, b, words, face, size, 0.12, None).size().x + 2.0 * b.px(pad)
}

/// How a button is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// A hairline box: BACK, CANCEL, EDIT A COPY IN MECHLAB.
    Outline,
    /// An amber line and tint: CHANGE MECH.
    Amber,
    /// Solid amber, dark words: USE FOR, SAVE, READY.
    Primary,
    /// The page's own action: solid amber with the arrow after its word.
    Go,
    /// Solid red: OVERWRITE, DISCARD.
    Danger,
    /// The small boxed word inside a panel: CHANGE, ROLL.
    Small,
}

fn button_type(b: B, look: Look) -> (f32, f32) {
    match look {
        Look::Small => (10.0, 0.12),
        Look::Go => (if b.touch { 16.0 } else { 13.0 }, 0.12),
        Look::Primary | Look::Danger => (if b.touch { 14.0 } else { 12.0 }, 0.1),
        Look::Outline | Look::Amber => (if b.touch { 14.0 } else { 12.0 }, 0.1),
    }
}

/// The arrow's room after a [`Look::Go`] word, in board pixels.
const ARROW: f32 = 15.0;

/// A button's width for its word, with `pad` board pixels each side.
pub(super) fn button_width(
    painter: &egui::Painter,
    b: B,
    label: &str,
    look: Look,
    pad: f32,
) -> f32 {
    let (size, tracking) = button_type(b, look);
    let arrow = if look == Look::Go { b.px(ARROW) } else { 0.0 };
    text(painter, b, label, Face::C7, size, tracking, None)
        .size()
        .x
        + 2.0 * b.px(pad)
        + arrow
}

/// **A button**, in `rect`. A button that cannot act is drawn dimmed and
/// takes no press, and stays where it is: the boards dim, they do not hide.
pub(super) fn button(
    ui: &mut Ui,
    b: B,
    rect: egui::Rect,
    id: egui::Id,
    label: &str,
    look: Look,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = ui::follow_focus(ui.interact(rect, id, sense));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let hot = enabled && (response.hovered() || response.has_focus());
    let down = enabled && response.is_pointer_button_down_on();
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let (size, tracking) = button_type(b, look);
    let ink = match look {
        Look::Outline | Look::Small => {
            painter.rect_filled(
                rect,
                0.0,
                if down {
                    tone::white(0.14)
                } else if hot {
                    tone::white(0.07)
                } else {
                    egui::Color32::TRANSPARENT
                },
            );
            outline(
                &painter,
                rect,
                1.0,
                tone::white(if hot { 0.5 } else { 0.2 }),
            );
            if !enabled {
                colour(palette::TEXT_DISABLED)
            } else if hot {
                colour(palette::TEXT_TITLE)
            } else {
                colour(palette::TEXT)
            }
        }
        Look::Amber => {
            painter.rect_filled(
                rect,
                0.0,
                tone::amber(if down {
                    0.34
                } else if hot {
                    0.22
                } else {
                    0.12
                }),
            );
            outline(
                &painter,
                rect,
                1.0,
                tone::amber(if hot { 1.0 } else { 0.7 }),
            );
            colour(palette::AMBER_BRIGHT)
        }
        Look::Primary | Look::Go => {
            if enabled {
                painter.rect_filled(
                    rect,
                    0.0,
                    colour(if hot && !down {
                        palette::AMBER_BRIGHT
                    } else {
                        palette::AMBER
                    }),
                );
                colour(palette::ON_AMBER)
            } else {
                painter.rect_filled(rect, 0.0, tone::amber(0.25));
                egui::Color32::from_rgba_unmultiplied(0x1A, 0x14, 0x10, 153)
            }
        }
        Look::Danger => {
            painter.rect_filled(
                rect,
                0.0,
                if hot && !down {
                    egui::Color32::from_rgb(0xF0, 0x4B, 0x3C)
                } else {
                    tone::RED
                },
            );
            egui::Color32::WHITE
        }
    };
    let arrow = if look == Look::Go { b.px(ARROW) } else { 0.0 };
    let galley = text(
        &painter,
        b,
        label,
        Face::C7,
        size,
        tracking,
        Some(rect.width() - arrow),
    );
    let width = galley.size().x;
    let x = rect.center().x - (width + arrow) * 0.5;
    left(&painter, x, rect.center().y, galley, ink);
    if look == Look::Go {
        let (cx, cy, h) = (x + width + b.px(9.0), rect.center().y, b.px(3.5));
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(cx - h * 0.7, cy - h),
                egui::pos2(cx + h * 0.9, cy),
                egui::pos2(cx - h * 0.7, cy + h),
            ],
            ink,
            egui::Stroke::NONE,
        ));
    }
    if b.touch && response.has_focus() {
        ui::touch::kit::ring(&painter, rect, ui::touch::kit::Ring::Outside);
    }
    response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

/// **A tab**: a hairline box, amber line and tint when it is the open one.
/// `solid` fills the open tab with amber (the working copy's tabs and the
/// selector's class and technology chips).
#[allow(clippy::too_many_arguments)]
pub(super) fn tab(
    ui: &mut Ui,
    b: B,
    rect: egui::Rect,
    id: egui::Id,
    label: &str,
    on: bool,
    solid: bool,
    size: f32,
) -> egui::Response {
    let response = ui::follow_focus(ui.interact(rect, id, egui::Sense::click()));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label)
    });
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let ink = if on && solid {
        painter.rect_filled(rect, 0.0, colour(palette::AMBER));
        colour(palette::ON_AMBER)
    } else if on {
        painter.rect_filled(rect, 0.0, tone::amber(0.16));
        outline(&painter, rect, 1.0, colour(palette::AMBER));
        colour(palette::AMBER_BRIGHT)
    } else {
        painter.rect_filled(
            rect,
            0.0,
            if solid {
                tone::black(if hot { 0.5 } else { 0.3 })
            } else if hot {
                tone::white(0.06)
            } else {
                egui::Color32::TRANSPARENT
            },
        );
        outline(
            &painter,
            rect,
            1.0,
            tone::white(if hot {
                0.45
            } else if solid {
                0.16
            } else {
                0.2
            }),
        );
        if hot {
            colour(palette::TEXT_TITLE)
        } else {
            colour(palette::TEXT_BODY)
        }
    };
    let galley = text(
        &painter,
        b,
        label,
        Face::C7,
        size,
        0.1,
        Some(rect.width() - b.px(4.0)),
    );
    centred(&painter, rect.center(), galley, ink);
    if b.touch && response.has_focus() {
        ui::touch::kit::ring(&painter, rect, ui::touch::kit::Ring::Inside);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The width a [`tab`] takes for its word with `pad` board pixels a side.
pub(super) fn tab_width(painter: &egui::Painter, b: B, label: &str, size: f32, pad: f32) -> f32 {
    text(painter, b, label, Face::C7, size, 0.1, None).size().x + 2.0 * b.px(pad)
}

/// A field's box: the board's dark fill and its line (amber for the field
/// being worked in). The text edit goes inside it.
pub(super) fn field_box(painter: &egui::Painter, rect: egui::Rect, lit: bool) {
    painter.rect_filled(rect, 0.0, tone::FIELD);
    if lit {
        outline(painter, rect, 1.5, colour(palette::AMBER));
    } else {
        outline(painter, rect, 1.0, tone::white(0.25));
    }
}

/// **A one-line text field** in `rect`, in the board's box, with `hint`
/// shown while it is empty. `inset` is the board's left padding and `after`
/// the room kept clear at its right (a hint such as ESC KEEPS).
#[allow(clippy::too_many_arguments)]
pub(super) fn field(
    ui: &mut Ui,
    b: B,
    rect: egui::Rect,
    id: egui::Id,
    value: &mut String,
    hint: &str,
    size: f32,
    inset: f32,
    after: f32,
    lit: bool,
    secret: bool,
) -> egui::Response {
    // The box goes under the words, so its line is chosen from the focus
    // the field held coming into this pass.
    let focused = ui.memory(|m| m.has_focus(id));
    field_box(ui.painter(), rect, lit || focused);
    let inner = egui::Rect::from_min_max(
        egui::pos2(rect.left() + b.px(inset), rect.top()),
        egui::pos2(rect.right() - b.px(after) - b.px(4.0), rect.bottom()),
    );
    let font = egui::FontId::new(b.px(size), egui::FontFamily::Name(Face::B5.family().into()));
    let response = ui.put(
        inner,
        egui::TextEdit::singleline(value)
            .id(id)
            .frame(false)
            .password(secret)
            .font(font.clone())
            .text_color(colour(palette::TEXT))
            .hint_text(
                RichText::new(hint)
                    .font(font)
                    .color(colour(palette::TEXT_DISABLED)),
            )
            .desired_width(inner.width())
            .vertical_align(Align::Center),
    );
    ui::follow_focus(response)
}

/// A column heading: amber-dim capitals at 10, as the boards' section labels.
pub(super) fn heading(painter: &egui::Painter, b: B, at: egui::Pos2, words: &str) -> egui::Rect {
    let galley = text(painter, b, words, Face::C6, 10.0, 0.14, None);
    let rect = egui::Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, colour(palette::AMBER_DIM));
    rect
}
