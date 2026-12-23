//! **The touch kit's first shared pieces** (lane touch-1; the kit is
//! `docs/design/touch-shell/touch-kit-a.md`, the owner's direction A).
//!
//! What every touch page builds on, so the later lanes draw their boards
//! with the same measures and the same looks:
//!
//! - [`Frame`]: the kit's 960 x 440 column placed on the screen the fit
//!   frame gives (`super::fit_scale`): centred, the side margins a wider
//!   display leaves, and the extra height a taller one gives going to the
//!   page (the bottom bar stays at the bottom: [`Frame::bottom_rect`]);
//!   [`Frame::nopress`] is the 16-unit edge nothing pressable enters.
//! - [`button`] in the kit's three kinds ([`Kind`]: glass, primary, danger,
//!   and the confirm page's solid danger), at the kit's sizes, **with a
//!   pressed look on touch-down** for every kind ([`look`]; the touch
//!   mechanics check's finding 2: today only glass shows one).
//! - [`bottom_bar`] with BACK at its left end, and [`BottomBar::primary`]'s
//!   place at its right.
//! - The kit's type sizes ([`size`]) and [`text`] to lay a line out in them.
//! - The focus ring, outside ([`Ring::Outside`], separate controls) or
//!   inside ([`Ring::Inside`], abutting rows): [`ring`] for a page that
//!   paints its own choice, and [`ring_inside`] to ask the host's ring
//!   (`super::super::draw_focus_ring`) to draw inside a widget.
//!
//! Every piece is for the touch shell only: [`fitted`] says whether the
//! host lays this pass out on the fit frame, and a page that asks it keeps
//! its desktop layout when it is not. One unit is one point on the fit
//! frame.

// The shared pieces later touch lanes take up (the rows, the danger gap, ...).
#![allow(dead_code)]

use std::sync::Arc;

use mercs_shell::theme::{Colour, palette};

/// The no-press edge (`touch.edge.nopress`): nothing pressable within 16
/// units of the screen's edge.
pub const EDGE: f32 = 16.0;
/// The page's side margin inside the column (`touch.margin`).
pub const MARGIN: f32 = 24.0;
/// The gap between two separate targets (`touch.target.gap`).
pub const GAP: f32 = 8.0;
/// A glass button: 48 high, at least 80 wide, its label 16 in from each
/// side (`touch.button.glass`).
pub const GLASS_HEIGHT: f32 = 48.0;
pub const GLASS_MIN_WIDTH: f32 = 80.0;
pub const GLASS_PADDING: f32 = 16.0;
/// The primary: 56 high, at least 152 wide, both bottom corners cut 12
/// (`touch.target.primary`).
pub const PRIMARY_HEIGHT: f32 = 56.0;
pub const PRIMARY_MIN_WIDTH: f32 = 152.0;
pub const PRIMARY_CUT: f32 = 12.0;
/// Danger never sits next to the primary: 32 apart, with a divider
/// (`touch.danger.gap`).
pub const DANGER_GAP: f32 = 32.0;
/// A list row, one line and two (`touch.row.one`, `touch.row.two`).
pub const ROW_ONE: f32 = 48.0;
pub const ROW_TWO: f32 = 56.0;
/// The bottom bar's top on the 440 frame, its buttons' top and the
/// primary's (`touch.bottombar*`).
pub const BOTTOM_BAR_TOP: f32 = 360.0;
pub const BAR_BUTTON_TOP: f32 = 372.0;
pub const BAR_PRIMARY_TOP: f32 = 368.0;
/// BACK: 120 x 48 at the bottom bar's left end (`touch.back`).
pub const BACK_WIDTH: f32 = 120.0;
/// **A turning preview's rest after a touch**, seconds (the owner,
/// 2026-12-09, 21:38: "if the rotating mech is touched, it stops rotating,
/// and the user can drag it's rotation with their finger. It then resumes
/// rotating again 5 seconds after it is last touched"): a finger or the
/// pad's right stick on the Hangar's Mech, the Store's prop or the
/// MechLab's Mech stops its turn at once, and it turns by itself again this
/// long after the last touch ends. One value for the three.
pub const TURN_RESUME_AFTER: f64 = 5.0;
/// The focus ring: 2 wide, 2 off the control outside (`focus.outside`).
pub const RING_WIDTH: f32 = 2.0;
pub const RING_OFFSET: f32 = 2.0;

/// **The kit's type sizes**, units (touch-kit-a.md, *Type*). Floor 14 for
/// anything a player must read, 12 for footnotes.
pub mod size {
    /// A tab-less page's title: 22 condensed 700, +.04em.
    pub const PAGE_TITLE: f32 = 22.0;
    /// A panel's title: 18 condensed 700, +.06em.
    pub const PANEL_TITLE: f32 = 18.0;
    /// A tab, a glass button, a list row's title: 16 condensed.
    pub const BUTTON: f32 = 16.0;
    /// The primary's label: 18 condensed 700, +.08em.
    pub const PRIMARY: f32 = 18.0;
    /// A chip's label: 14 condensed 600, +.08em.
    pub const CHIP: f32 = 14.0;
    /// Body, notice, explanation: 14 on a 20 line.
    pub const BODY: f32 = 14.0;
    pub const BODY_LINE: f32 = 20.0;
    /// Data: 14 mono 500.
    pub const DATA: f32 = 14.0;
    /// The balance: 18 mono 500.
    pub const BALANCE: f32 = 18.0;
    /// Label, column header, list sub, footnote: 12.
    pub const LABEL: f32 = 12.0;
}

/// **The type sizes offered to the owner** (lane wr10-touch5, the size
/// sheet `docs/design/touch-shell/touch-size-sheet.md`): his flight of the
/// touch shell asked for "refinements to font sizes for various parts", not
/// which; each candidate is a lever word he can fly and pick from, off by
/// default (`MERCS_TOUCH_SIZES`, words joined by commas, `all` for all).
///
/// - `reading`: the reading panes' type (`shell_touch`'s ramp) and the
///   kit's body and data, two up: body 16 to 18 (2.0 mm cap height on a
///   6.7 inch phone), data, labels and notices 14 to 16.
/// - `small`: everything under 14 (labels, list subs, footnotes, the
///   name row's place, the stepper's words) to 14.
/// - `buttons`: the condensed face two up: buttons, tabs and list titles 16
///   to 18, chips and status words 14 to 16, the primary and panel titles
///   18 to 20.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    pub reading: bool,
    pub small: bool,
    pub buttons: bool,
}

impl Sizes {
    /// The lever's words; an unknown word is left out.
    #[must_use]
    pub fn parse(words: &str) -> Self {
        let mut sizes = Self::default();
        for word in words.split([',', ' ']).map(str::trim) {
            match word.to_ascii_lowercase().as_str() {
                "reading" => sizes.reading = true,
                "small" => sizes.small = true,
                "buttons" => sizes.buttons = true,
                "all" => {
                    sizes = Self {
                        reading: true,
                        small: true,
                        buttons: true,
                    };
                }
                _ => {}
            }
        }
        sizes
    }

    /// The size a run of `size` in `face` takes under these candidates (the
    /// size itself with none).
    #[must_use]
    pub fn size(self, size: f32, face: Face) -> f32 {
        if self.small && size < 14.0 {
            return 14.0;
        }
        match face {
            Face::Body | Face::Mono if self.reading && (14.0..=16.0).contains(&size) => size + 2.0,
            Face::Condensed | Face::CondensedLight
                if self.buttons && (14.0..=18.0).contains(&size) =>
            {
                size + 2.0
            }
            _ => size,
        }
    }
}

/// The lever's candidates, read once (`MERCS_TOUCH_SIZES`).
#[must_use]
pub fn sizes() -> Sizes {
    static SIZES: std::sync::OnceLock<Sizes> = std::sync::OnceLock::new();
    *SIZES.get_or_init(|| {
        std::env::var("MERCS_TOUCH_SIZES")
            .map(|words| Sizes::parse(&words))
            .unwrap_or_default()
    })
}

/// A face of the kit's type: the token sheet's three families at the
/// weights the shell loads (`ui::install_theme`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Barlow Condensed 700: titles, buttons, the selected tab.
    Condensed,
    /// Barlow Condensed 600: a tab at rest, a chip, a label.
    CondensedLight,
    /// Barlow 400: body text.
    Body,
    /// IBM Plex Mono 400: figures, footnotes.
    Mono,
}

impl Face {
    fn family(self) -> egui::FontFamily {
        egui::FontFamily::Name(
            match self {
                Self::Condensed => "condensed-700",
                Self::CondensedLight => "condensed-600",
                Self::Body => "body-400",
                Self::Mono => "mono-400",
            }
            .into(),
        )
    }
}

/// **A line in the kit's type**: `size` units of `face`, `tracking` em
/// between letters, in the painter's colour (the galley is laid out in
/// `PLACEHOLDER`; `Painter::galley` gives it its ink). `wrap` wraps it at
/// that width.
#[must_use]
pub fn text(
    painter: &egui::Painter,
    words: &str,
    size: f32,
    face: Face,
    tracking: f32,
    wrap: Option<f32>,
) -> Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::single_section(words.to_owned(), format(size, face, tracking));
    if let Some(width) = wrap {
        job.wrap.max_width = width;
    }
    painter.layout_job(job)
}

/// [`text`]'s format, in the painter's colour.
#[must_use]
pub fn format(size: f32, face: Face, tracking: f32) -> egui::TextFormat {
    let size = sizes().size(size, face);
    egui::TextFormat {
        font_id: egui::FontId::new(size, face.family()),
        extra_letter_spacing: tracking * size,
        color: egui::Color32::PLACEHOLDER,
        ..Default::default()
    }
}

/// A theme colour as the toolkit's.
#[must_use]
pub fn colour(c: Colour) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// The context flag the host sets on every pass it lays out on the fit
/// frame (`UiHost::run`).
pub const FITTED: &str = "touch-fitted";

/// **Whether this pass is laid out on the touch frame**: the host takes
/// touch and fits the kit's frame. A page reads it to pick its touch
/// layout; on the desktop (the switch off) it is false and nothing moves.
#[must_use]
pub fn fitted(context: &egui::Context) -> bool {
    context
        .data(|d| d.get_temp::<bool>(egui::Id::new(FITTED)))
        .unwrap_or(false)
}

/// **The kit's column on the screen.** The fit frame shows at least 960 x
/// 440 units; the column is 960 wide, centred (a wider display's slack is
/// side margin, the backdrop showing there), as tall as the screen (a
/// taller display's slack is the page's: [`Self::extra`]). A page places
/// its parts in the board's units with [`Self::rect`] (anchored at the
/// top) or [`Self::bottom_rect`] (the bottom bar's, anchored at the
/// bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The whole screen, in points.
    pub screen: egui::Rect,
    /// The column: 960 wide (the screen's width, if narrower), full height.
    pub column: egui::Rect,
}

impl Frame {
    /// Place the column on a screen of this rect.
    #[must_use]
    pub fn place(screen: egui::Rect) -> Self {
        let width = super::FRAME.x.min(screen.width());
        let left = screen.center().x - width * 0.5;
        let column = egui::Rect::from_min_max(
            egui::pos2(left, screen.top()),
            egui::pos2(left + width, screen.bottom()),
        );
        Self { screen, column }
    }

    /// The column on the context's screen.
    #[must_use]
    pub fn of(context: &egui::Context) -> Self {
        Self::place(context.screen_rect())
    }

    /// The height a display taller than the frame gives the page, units.
    #[must_use]
    pub fn extra(&self) -> f32 {
        (self.column.height() - super::FRAME.y).max(0.0)
    }

    /// The board's point (`x`, `y`) on the screen, from the column's top.
    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> egui::Pos2 {
        self.column.min + egui::vec2(x, y)
    }

    /// The board's rect at (`x`, `y`), `w` x `h`, from the column's top.
    #[must_use]
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(self.at(x, y), egui::vec2(w, h))
    }

    /// The board's rect for a part anchored at the bottom (the bottom bar
    /// and what sits in it): `y` on the 440 frame, moved down by
    /// [`Self::extra`].
    #[must_use]
    pub fn bottom_rect(&self, x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        self.rect(x, y + self.extra(), w, h)
    }

    /// **The rect nothing pressable leaves**: the screen inset by [`EDGE`]
    /// on every side.
    #[must_use]
    pub fn nopress(&self) -> egui::Rect {
        self.screen.shrink(EDGE)
    }
}

/// A button's kind (touch-kit-a.md, *Targets*, *States*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Glass: the ordinary action, BACK, CLOSE. 48 high.
    Glass,
    /// The page's one primary: amber, cut corners. 56 high.
    Primary,
    /// Danger, outlined: RELEASE, DELETE, DECLINE. 48 high.
    Danger,
    /// **The page that asks once**'s destructive button (board 2, decision
    /// 6): solid danger red (`#E0392B`), white text. 56 high.
    DangerSolid,
}

impl Kind {
    /// The kind's height, units.
    #[must_use]
    pub const fn height(self) -> f32 {
        match self {
            Self::Glass | Self::Danger => GLASS_HEIGHT,
            Self::Primary | Self::DangerSolid => PRIMARY_HEIGHT,
        }
    }

    /// The kind's least width, units.
    #[must_use]
    pub const fn min_width(self) -> f32 {
        match self {
            Self::Glass | Self::Danger => GLASS_MIN_WIDTH,
            Self::Primary | Self::DangerSolid => PRIMARY_MIN_WIDTH,
        }
    }

    /// The label's size, units.
    #[must_use]
    pub const fn text_size(self) -> f32 {
        match self {
            Self::Glass | Self::Danger => size::BUTTON,
            Self::Primary | Self::DangerSolid => size::PRIMARY,
        }
    }
}

/// A button's state: at rest, pressed (a finger or the mouse down on it,
/// from touch-down until the release), or disabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Rest,
    Pressed,
    Disabled,
}

/// What a button paints: its fill, its 1-unit stroke (none when
/// transparent) and its label's ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub fill: egui::Color32,
    pub stroke: egui::Color32,
    pub ink: egui::Color32,
}

/// White at a share of full.
fn white(alpha: f32) -> egui::Color32 {
    egui::Color32::from_white_alpha((alpha * 255.0).round() as u8)
}

/// The danger tint (`#FF4B3A`, money.neg) at a share of full.
fn danger_tint(alpha: f32) -> egui::Color32 {
    let red = palette::MONEY_NEG;
    egui::Color32::from_rgba_unmultiplied(red.r, red.g, red.b, (alpha * 255.0).round() as u8)
}

/// **A button's look in a state** (touch-kit-a.md, *States and colours*):
///
/// - glass: white .06 and stroke.control at rest; pressed white .18,
///   stroke .40, white text (`pressed.glass`);
/// - primary: amber at rest; pressed amber.dim (`pressed.primary`);
/// - danger: danger .08 and stroke .50, money.neg text at rest; pressed .22
///   and .80, white text (`pressed.danger`);
/// - solid danger: `#E0392B` with white text at rest; pressed the darker
///   red, as the primary goes to its dim;
/// - disabled: the fill faint, the text the disabled ink.
#[must_use]
pub fn look(kind: Kind, state: State) -> Look {
    let text = colour(palette::TEXT);
    let title = colour(palette::TEXT_TITLE);
    match (kind, state) {
        (_, State::Disabled) => Look {
            fill: white(0.02),
            stroke: white(0.10),
            ink: colour(palette::TEXT_DISABLED),
        },
        (Kind::Glass, State::Rest) => Look {
            fill: white(0.06),
            stroke: colour(palette::STROKE_CONTROL),
            ink: text,
        },
        (Kind::Glass, State::Pressed) => Look {
            fill: white(0.18),
            stroke: white(0.40),
            ink: title,
        },
        (Kind::Primary, State::Rest) => Look {
            fill: colour(palette::AMBER),
            stroke: egui::Color32::TRANSPARENT,
            ink: colour(palette::ON_AMBER),
        },
        (Kind::Primary, State::Pressed) => Look {
            fill: colour(palette::AMBER_DIM),
            stroke: egui::Color32::TRANSPARENT,
            ink: colour(palette::ON_AMBER),
        },
        (Kind::Danger, State::Rest) => Look {
            fill: danger_tint(0.08),
            stroke: danger_tint(0.50),
            ink: colour(palette::MONEY_NEG),
        },
        (Kind::Danger, State::Pressed) => Look {
            fill: danger_tint(0.22),
            stroke: danger_tint(0.80),
            ink: title,
        },
        (Kind::DangerSolid, State::Rest) => Look {
            fill: colour(palette::DANGER),
            stroke: egui::Color32::TRANSPARENT,
            ink: title,
        },
        (Kind::DangerSolid, State::Pressed) => Look {
            fill: egui::Color32::from_rgb(0x9E, 0x26, 0x1C),
            stroke: egui::Color32::TRANSPARENT,
            ink: title,
        },
    }
}

/// The width a button of `kind` needs for `label`: the label and its
/// padding, never under the kind's least.
#[must_use]
pub fn button_width(painter: &egui::Painter, label: &str, kind: Kind) -> f32 {
    let galley = text(
        painter,
        label,
        kind.text_size(),
        Face::Condensed,
        0.08,
        None,
    );
    (galley.size().x + 2.0 * GLASS_PADDING).max(kind.min_width())
}

/// A primary's outline: the rect with both bottom corners cut.
#[must_use]
pub fn cut_outline(rect: egui::Rect, cut: f32) -> Vec<egui::Pos2> {
    let cut = cut.min(rect.height() * 0.5).min(rect.width() * 0.5);
    vec![
        rect.left_top(),
        rect.right_top(),
        egui::pos2(rect.right(), rect.bottom() - cut),
        egui::pos2(rect.right() - cut, rect.bottom()),
        egui::pos2(rect.left() + cut, rect.bottom()),
        egui::pos2(rect.left(), rect.bottom() - cut),
    ]
}

/// Paint a button of `kind` in `state` at `rect`.
pub fn paint_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    label: &str,
    kind: Kind,
    state: State,
) {
    let look = look(kind, state);
    if kind == Kind::Primary && state != State::Disabled {
        painter.add(egui::Shape::convex_polygon(
            cut_outline(rect, PRIMARY_CUT),
            look.fill,
            egui::Stroke::NONE,
        ));
    } else {
        painter.rect_filled(rect, 0.0, look.fill);
        if look.stroke != egui::Color32::TRANSPARENT {
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, look.stroke),
                egui::StrokeKind::Inside,
            );
        }
    }
    let galley = text(
        painter,
        label,
        kind.text_size(),
        Face::Condensed,
        0.08,
        None,
    );
    painter.galley(rect.center() - galley.size() * 0.5, galley, look.ink);
}

/// **A kit button** at `rect`, pressed from touch-down until the release
/// (the press acts on the release inside it, egui's own rule). Disabled,
/// it takes nothing and is no pad stop. `id` must be stable across passes.
pub fn button(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    label: &str,
    kind: Kind,
    enabled: bool,
) -> egui::Response {
    button_sensing(ui, id, rect, label, kind, enabled, enabled)
}

/// [`button`] greyed and pressable all the same, for one whose press says
/// what it waits for.
pub fn button_waiting(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    label: &str,
    kind: Kind,
    waiting: bool,
) -> egui::Response {
    button_sensing(ui, id, rect, label, kind, !waiting, true)
}

fn button_sensing(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    label: &str,
    kind: Kind,
    enabled: bool,
    pressable: bool,
) -> egui::Response {
    let sense = if pressable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = super::super::follow_focus(ui.interact(rect, id, sense));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let state = if !enabled {
        State::Disabled
    } else if response.is_pointer_button_down_on() {
        State::Pressed
    } else {
        State::Rest
    };
    paint_button(ui.painter(), rect, label, kind, state);
    response
}

/// **The stepper** (`touch.stepper`, the kit board's *STEPPER*): a 48 x 48
/// button either side of a 72 value, 8 apart.
pub const STEPPER_BUTTON: f32 = 48.0;
pub const STEPPER_VALUE: f32 = 72.0;
/// The stepper's whole width: 184.
pub const STEPPER_WIDTH: f32 = 2.0 * STEPPER_BUTTON + STEPPER_VALUE + 2.0 * GAP;
/// The stepper's value: 16 Plex (the type table's *data*, the stepper's
/// size); the buttons' `-` and `+`, 20 Plex.
pub const STEPPER_VALUE_SIZE: f32 = 16.0;
pub const STEPPER_GLYPH_SIZE: f32 = 20.0;
/// **A held button steps again**: first after this many seconds, then every
/// [`STEPPER_REPEAT_EVERY`], so a long range (foliage distance's 74 stops)
/// is not a press a stop. A tap is one step, as ever.
pub const STEPPER_REPEAT_AFTER: f64 = 0.45;
pub const STEPPER_REPEAT_EVERY: f64 = 0.08;
/// How far a press may move and stay a press (egui's own click distance):
/// past it, a scroll.
pub const STEPPER_SLOP: f32 = 6.0;

/// The stepper's three parts with its right edge at `right` and its middle
/// at `cy`: the lower button, the value, the higher button.
#[must_use]
pub fn stepper_rects(right: f32, cy: f32) -> [egui::Rect; 3] {
    stepper_rects_sized(right, cy, STEPPER_VALUE, GAP)
}

/// [`stepper_rects`] with the value `value` wide and `gap` either side of
/// it (board 3's armour rows: 48 buttons, a value of 56, gaps of 4).
#[must_use]
pub fn stepper_rects_sized(right: f32, cy: f32, value: f32, gap: f32) -> [egui::Rect; 3] {
    let (value_width, gap_width) = (value, gap);
    let at = |x: f32, w: f32| {
        egui::Rect::from_min_size(
            egui::pos2(x, cy - STEPPER_BUTTON * 0.5),
            egui::vec2(w, STEPPER_BUTTON),
        )
    };
    let higher = at(right - STEPPER_BUTTON, STEPPER_BUTTON);
    let value = at(higher.left() - gap_width - value_width, value_width);
    let lower = at(value.left() - gap_width - STEPPER_BUTTON, STEPPER_BUTTON);
    [lower, value, higher]
}

/// A held stepper button: the time it went down, where the press began
/// (a later press is another), and the steps it has given by holding.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    since: f64,
    origin: Option<egui::Pos2>,
    given: u32,
}

/// **The steps a held button has earned** `elapsed` seconds after going
/// down: none before [`STEPPER_REPEAT_AFTER`], then one, and one more each
/// [`STEPPER_REPEAT_EVERY`].
#[must_use]
pub fn repeats_due(elapsed: f64) -> u32 {
    if elapsed < STEPPER_REPEAT_AFTER {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let more = ((elapsed - STEPPER_REPEAT_AFTER) / STEPPER_REPEAT_EVERY).floor() as u32;
    1 + more
}

/// The value's galley in the widest face that fits the 72 (the board's 16
/// Plex for a figure; a word or a long figure in the condensed face, 16 then
/// 14; past that, clipped).
fn stepper_words(painter: &egui::Painter, words: &str, width: f32) -> Arc<egui::Galley> {
    let room = width - 8.0;
    let mono = text(painter, words, STEPPER_VALUE_SIZE, Face::Mono, 0.0, None);
    if mono.size().x <= room {
        return mono;
    }
    let wide = text(
        painter,
        words,
        STEPPER_VALUE_SIZE,
        Face::Condensed,
        0.02,
        None,
    );
    if wide.size().x <= room {
        return wide;
    }
    text(painter, words, size::DATA, Face::Condensed, 0.02, None)
}

/// **A kit stepper** with its right edge at `right` and its middle at `cy`:
/// `words` (the value, in `ink`) between `-` and `+`. Answers the step a
/// press gave, -1 or 1: a tap steps once on its release (egui's rule, as a
/// kit button); a held button steps again from [`STEPPER_REPEAT_AFTER`],
/// and its release then adds none. `lower` and `higher` say whether there is
/// a step that way: a button with none is disabled, and `enabled` false
/// disables both and greys the value. **One pad stop**: the buttons take a
/// finger or the mouse but never the focus (`Sense::CLICK` without
/// `FOCUSABLE`); the row or control around it is the stop, and Left and
/// Right step it there. `id` must be stable across passes.
#[allow(clippy::too_many_arguments)]
pub fn stepper(
    ui: &mut egui::Ui,
    id: egui::Id,
    right: f32,
    cy: f32,
    words: &str,
    ink: egui::Color32,
    lower: bool,
    higher: bool,
    enabled: bool,
) -> Option<i8> {
    stepper_sized(
        ui,
        id,
        right,
        cy,
        words,
        ink,
        [lower, higher, enabled],
        STEPPER_VALUE,
        GAP,
    )
}

/// [`stepper`] with its value `value` wide and `gap` either side of it
/// ([`stepper_rects_sized`]); `open` is `[lower, higher, enabled]`.
#[allow(clippy::too_many_arguments)]
pub fn stepper_sized(
    ui: &mut egui::Ui,
    id: egui::Id,
    right: f32,
    cy: f32,
    words: &str,
    ink: egui::Color32,
    open: [bool; 3],
    value: f32,
    gap: f32,
) -> Option<i8> {
    let [lower, higher, enabled] = open;
    let [down, shown, up] = stepper_rects_sized(right, cy, value, gap);
    let now = ui.input(|i| i.time);
    let mut step = None;
    for (at, by, open, name, glyph) in [
        (down, -1i8, lower, "lower", "-"),
        (up, 1, higher, "higher", "+"),
    ] {
        let open = open && enabled;
        let sense = if open {
            egui::Sense::CLICK
        } else {
            egui::Sense::hover()
        };
        let response = ui.interact(at, id.with(name), sense);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                open,
                if by < 0 { "Less" } else { "More" },
            )
        });
        let key = id.with((name, "held"));
        // Down on it, or still down after egui lets go of a press held past
        // its click duration (0.8 s), once this press began on it.
        let origin = ui.input(|i| i.pointer.press_origin());
        let still = ui
            .data(|d| d.get_temp::<Held>(key))
            .is_some_and(|held| held.origin.is_some() && held.origin == origin)
            && ui.input(|i| i.pointer.primary_down());
        let pressed = open && (response.is_pointer_button_down_on() || still);
        if pressed {
            let mut held = ui
                .data(|d| d.get_temp::<Held>(key))
                .filter(|held| held.origin == origin)
                .unwrap_or(Held {
                    since: now,
                    origin,
                    given: 0,
                });
            // **A press that moves is a scroll** (the rows' scroll takes a
            // drag that starts on a button): past egui's click distance it
            // steps no more, not even on its release.
            let moved = ui.input(|i| {
                i.pointer
                    .press_origin()
                    .zip(i.pointer.interact_pos())
                    .is_some_and(|(from, to)| from.distance(to) > STEPPER_SLOP)
            });
            if moved {
                held.given = u32::MAX;
            } else if repeats_due(now - held.since) > held.given {
                held.given += 1;
                step = Some(by);
            }
            ui.data_mut(|d| d.insert_temp(key, held));
            // Keep the passes coming while it is held, as a phone's host
            // draws only when asked.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(STEPPER_REPEAT_EVERY));
        } else {
            let held = ui.data_mut(|d| d.remove_temp::<Held>(key));
            if open && response.clicked() && held.is_none_or(|h| h.given == 0) {
                step = Some(by);
            }
        }
        let state = if !open {
            State::Disabled
        } else if pressed {
            State::Pressed
        } else {
            State::Rest
        };
        let look = look(Kind::Glass, state);
        let painter = ui.painter();
        painter.rect_filled(at, 0.0, look.fill);
        painter.rect_stroke(
            at,
            0.0,
            egui::Stroke::new(1.0, look.stroke),
            egui::StrokeKind::Inside,
        );
        let glyph = text(painter, glyph, STEPPER_GLYPH_SIZE, Face::Mono, 0.0, None);
        painter.galley(at.center() - glyph.size() * 0.5, glyph, look.ink);
    }
    let painter = ui.painter();
    let galley = stepper_words(painter, words, value);
    let ink = if enabled {
        ink
    } else {
        colour(palette::TEXT_DISABLED)
    };
    painter
        .with_clip_rect(shown)
        .galley(shown.center() - galley.size() * 0.5, galley, ink);
    step
}

/// **The career frame's rows** (`touch.namerow`, `touch.tabrow`,
/// `touch.page`): the name row y 0-36, the tab row 36-96, the page from 104.
pub const NAME_ROW: f32 = 36.0;
pub const TAB_ROW_BOTTOM: f32 = 96.0;
pub const PAGE_TOP: f32 = 104.0;
/// **A tab** (`touch.tab`): 94 x 48 at y 42, x = 24 + 102 i, both bottom
/// corners cut 10.
pub const TAB_TOP: f32 = 42.0;
pub const TAB_WIDTH: f32 = 94.0;
pub const TAB_PITCH: f32 = 102.0;
pub const TAB_CUT: f32 = 10.0;
/// **The unread square** (`unread`): 6 x 6 amber, 4 after the label.
pub const UNREAD: f32 = 6.0;
pub const UNREAD_GAP: f32 = 4.0;

/// One tab of the strip: its label, whether it is the page shown, whether
/// it has something unread, and whether it is open in this career (a tab
/// that is not still takes a press, and the shell says why; its label is
/// the disabled ink).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tab<'a> {
    pub label: &'a str,
    pub selected: bool,
    pub unread: bool,
    pub open: bool,
}

/// Tab `index`'s rect on the strip.
#[must_use]
pub fn tab_rect(frame: &Frame, index: usize) -> egui::Rect {
    #[allow(clippy::cast_precision_loss)]
    let x = MARGIN + TAB_PITCH * index as f32;
    frame.rect(x, TAB_TOP, TAB_WIDTH, GLASS_HEIGHT)
}

/// **A tab's look**: the chosen one amber with the dark ink (pressed, the
/// dim amber); the others glass (pressed, the pressed glass), their label
/// in the text ink, or the disabled ink where not open. Both bottom corners
/// cut [`TAB_CUT`]; the label 16 condensed, 700 chosen and 600 not, and the
/// unread square [`UNREAD_GAP`] after it.
pub fn paint_tab(painter: &egui::Painter, rect: egui::Rect, tab: &Tab<'_>, pressed: bool) {
    let (fill, stroke, ink) = if tab.selected {
        let fill = if pressed {
            palette::AMBER_DIM
        } else {
            palette::AMBER
        };
        (
            colour(fill),
            egui::Color32::TRANSPARENT,
            colour(palette::ON_AMBER),
        )
    } else {
        let state = if pressed { State::Pressed } else { State::Rest };
        let look = look(Kind::Glass, state);
        let ink = if tab.open {
            look.ink
        } else {
            colour(palette::TEXT_DISABLED)
        };
        (look.fill, look.stroke, ink)
    };
    let outline = cut_outline(rect, TAB_CUT);
    painter.add(egui::Shape::convex_polygon(
        outline.clone(),
        fill,
        egui::Stroke::NONE,
    ));
    if stroke != egui::Color32::TRANSPARENT {
        painter.add(egui::Shape::closed_line(
            outline,
            egui::Stroke::new(1.0, stroke),
        ));
    }
    let face = if tab.selected {
        Face::Condensed
    } else {
        Face::CondensedLight
    };
    let words = text(painter, tab.label, size::BUTTON, face, 0.02, None);
    let mark = if tab.unread { UNREAD_GAP + UNREAD } else { 0.0 };
    let left = rect.center().x - (words.size().x + mark) * 0.5;
    let top = rect.center().y - words.size().y * 0.5;
    let square = egui::Rect::from_min_size(
        egui::pos2(
            left + words.size().x + UNREAD_GAP,
            rect.center().y - UNREAD * 0.5,
        ),
        egui::vec2(UNREAD, UNREAD),
    );
    painter
        .with_clip_rect(rect.shrink(2.0))
        .galley(egui::pos2(left, top), words, ink);
    if tab.unread {
        let unread = if tab.selected {
            palette::ON_AMBER
        } else {
            palette::AMBER_BRIGHT
        };
        painter.rect_filled(square, 0.0, colour(unread));
    }
}

/// What the strip leaves for the host: its tabs, and the page band under
/// it, for the Down step ([`down_band`]); the pass it was drawn in.
#[derive(Clone, Debug, Default)]
struct Strip {
    tabs: Vec<egui::Id>,
    page: (f32, f32),
    pass: u64,
}

const STRIP: &str = "touch-kit-strip";

/// **The tab strip** (direction A, the Strip: all nine tabs on their own
/// row, as on the desktop): the row's glass y 36-96 across the screen with
/// its base line, and a [`tab_rect`] each, pressed from touch-down. Answers
/// the tab pressed. Each tab is a pad stop; **Down from any tab goes to the
/// page's first control** ([`down_band`]), where by layout alone Down
/// from tabs 4 to 9 dropped past the page to the bottom bar.
pub fn tab_strip(ui: &mut egui::Ui, frame: &Frame, tabs: &[Tab<'_>]) -> Option<usize> {
    let row = egui::Rect::from_min_max(
        egui::pos2(frame.screen.left(), frame.at(0.0, NAME_ROW).y),
        egui::pos2(frame.screen.right(), frame.at(0.0, TAB_ROW_BOTTOM).y),
    );
    let painter = ui.painter().clone();
    painter.rect_filled(row, 0.0, colour(palette::BAR_GLASS));
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(row.left(), row.bottom() - 1.0), row.max),
        0.0,
        colour(palette::STROKE_GLASS),
    );
    let mut pressed = None;
    let mut ids = Vec::with_capacity(tabs.len());
    for (index, tab) in tabs.iter().enumerate() {
        let rect = tab_rect(frame, index);
        let id = egui::Id::new(("touch-kit-tab", index));
        ids.push(id);
        let response = super::super::follow_focus(ui.interact(rect, id, egui::Sense::click()));
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, tab.selected, tab.label)
        });
        paint_tab(&painter, rect, tab, response.is_pointer_button_down_on());
        if response.clicked() {
            pressed = Some(index);
        }
    }
    let page = (
        frame.at(0.0, PAGE_TOP - GAP).y,
        frame.bottom_rect(0.0, BOTTOM_BAR_TOP, 0.0, 0.0).top(),
    );
    let pass = ui.ctx().cumulative_pass_nr();
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            egui::Id::new(STRIP),
            Strip {
                tabs: ids,
                page,
                pass,
            },
        );
    });
    pressed
}

/// **The page band Down from a tab goes into**, between passes
/// (`UiHost::push_pad_step`): when `focused` is a tab of the strip drawn in
/// the last pass, the page's top and bottom (from just under the tab row to
/// the bottom bar's top); `None` otherwise, and the step goes as any other.
/// The host takes the first control in it in reading order (the top-most,
/// the left-most of those level with it), not in code order: the pages draw
/// their bottom bar and their areas in no one order.
#[must_use]
pub fn down_band(context: &egui::Context, focused: egui::Id) -> Option<(f32, f32)> {
    let strip = context.data(|d| d.get_temp::<Strip>(egui::Id::new(STRIP)))?;
    (strip.pass + 1 == context.cumulative_pass_nr() && strip.tabs.contains(&focused))
        .then_some(strip.page)
}

/// Where the focus ring goes round a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    /// Outside, 2 off: a separate control (`focus.outside`).
    Outside,
    /// Inside, inset: an abutting list row, where an outside ring would
    /// cover its neighbours (`focus.inside`).
    Inside,
}

/// The ring's rect and stroke kind for a control at `rect`.
#[must_use]
pub fn ring_rect(rect: egui::Rect, ring: Ring) -> (egui::Rect, egui::StrokeKind) {
    match ring {
        Ring::Outside => (rect.expand(RING_OFFSET), egui::StrokeKind::Outside),
        Ring::Inside => (rect, egui::StrokeKind::Inside),
    }
}

/// **The focus ring**, amber.bright, painted round `rect`: for a page that
/// keeps its own choice (the pause menu) rather than egui's focus.
pub fn ring(painter: &egui::Painter, rect: egui::Rect, ring: Ring) {
    let (rect, kind) = ring_rect(rect, ring);
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(RING_WIDTH, colour(palette::AMBER_BRIGHT)),
        kind,
    );
}

/// The context key under which a widget asks for the inside ring.
fn inside_key(id: egui::Id) -> egui::Id {
    egui::Id::new(("touch-ring-inside", id))
}

/// **Ask the host's focus ring to draw inside this widget** (an abutting
/// list row). Call it each pass the widget is drawn.
pub fn ring_inside(context: &egui::Context, id: egui::Id) {
    context.data_mut(|d| d.insert_temp(inside_key(id), true));
}

/// Whether a widget asked for the inside ring.
#[must_use]
pub fn wants_ring_inside(context: &egui::Context, id: egui::Id) -> bool {
    context
        .data(|d| d.get_temp::<bool>(inside_key(id)))
        .unwrap_or(false)
}

/// What [`bottom_bar`] drew: the bar's rect and BACK's answer.
pub struct BottomBar {
    pub rect: egui::Rect,
    pub frame: Frame,
    pub back: Option<egui::Response>,
}

impl BottomBar {
    /// The primary's place: `width` wide, ending at the column's x 936
    /// (`touch.bottombar.primary`).
    #[must_use]
    pub fn primary(&self, width: f32) -> egui::Rect {
        let right = super::FRAME.x - MARGIN;
        self.frame
            .bottom_rect(right - width, BAR_PRIMARY_TOP, width, PRIMARY_HEIGHT)
    }

    /// A glass button's place in the bar, `width` wide, at the column's
    /// `x` (`touch.bottombar.button`).
    #[must_use]
    pub fn button(&self, x: f32, width: f32) -> egui::Rect {
        self.frame
            .bottom_rect(x, BAR_BUTTON_TOP, width, GLASS_HEIGHT)
    }
}

/// **The bottom bar** (y 360-440 of the frame, at the screen's bottom,
/// bar.glass the screen's whole width, a hairline on top) and **BACK at its
/// left end** when `back` names it (`"BACK"`, `"CLOSE"`, ...), 120 x 48 at
/// x 24. The page then places its own buttons at [`BottomBar::button`] and
/// [`BottomBar::primary`].
pub fn bottom_bar(ui: &mut egui::Ui, frame: Frame, back: Option<&str>) -> BottomBar {
    let top = frame.bottom_rect(0.0, BOTTOM_BAR_TOP, 0.0, 0.0).top();
    let rect = egui::Rect::from_min_max(
        egui::pos2(frame.screen.left(), top),
        frame.screen.right_bottom(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, colour(palette::BAR_GLASS));
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        colour(palette::STROKE_GLASS),
    );
    let mut bar = BottomBar {
        rect,
        frame,
        back: None,
    };
    if let Some(label) = back {
        let place = bar.button(MARGIN, BACK_WIDTH);
        bar.back = Some(button(
            ui,
            egui::Id::new("touch-bottom-back"),
            place,
            label,
            Kind::Glass,
            true,
        ));
    }
    bar
}

/// **A segment** (`touch.segment`: 48 high, at least 96 wide, two to five
/// in a row; board 2's ORDERS / JOURNAL and TRANSMISSION / LANCE): the one
/// shown amber with the dark ink and the 700 face, the others glass with
/// the 600; pressed from touch-down (the dim amber, the pressed glass). A
/// pad stop each; answers the press. `id` must be stable across passes.
pub fn segment(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    label: &str,
    selected: bool,
) -> egui::Response {
    let response = super::super::follow_focus(ui.interact(rect, id, egui::Sense::click()));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    let pressed = response.is_pointer_button_down_on();
    let (fill, stroke, ink, face) = if selected {
        let fill = if pressed {
            palette::AMBER_DIM
        } else {
            palette::AMBER
        };
        (
            colour(fill),
            colour(fill),
            colour(palette::ON_AMBER),
            Face::Condensed,
        )
    } else {
        let state = if pressed { State::Pressed } else { State::Rest };
        let look = look(Kind::Glass, state);
        (look.fill, look.stroke, look.ink, Face::CondensedLight)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let words = text(painter, label, size::BUTTON, face, 0.08, None);
    painter
        .with_clip_rect(rect.shrink(2.0))
        .galley(rect.center() - words.size() * 0.5, words, ink);
    response
}

/// **A chip** (`touch.chip`: 48 high, at least 64 wide, a 4-unit category
/// bar at its left; board 2's salvage filters): the chosen one with the
/// amber tint and outline, the others glass; the label 14 condensed 600,
/// +.08em; pressed from touch-down. A pad stop; answers the press.
pub fn chip(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    label: &str,
    selected: bool,
    bar: Option<egui::Color32>,
) -> egui::Response {
    let response = super::super::follow_focus(ui.interact(rect, id, egui::Sense::click()));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    let pressed = response.is_pointer_button_down_on();
    let amber = palette::AMBER;
    let (fill, stroke) = if pressed {
        let look = look(Kind::Glass, State::Pressed);
        (look.fill, look.stroke)
    } else if selected {
        (
            egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 26),
            colour(amber),
        )
    } else {
        let look = look(Kind::Glass, State::Rest);
        (look.fill, look.stroke)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    if let Some(bar) = bar {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height())),
            0.0,
            bar,
        );
    }
    let words = text(painter, label, size::CHIP, Face::CondensedLight, 0.08, None);
    painter.with_clip_rect(rect.shrink(2.0)).galley(
        rect.center() - words.size() * 0.5,
        words,
        colour(palette::TEXT_TITLE),
    );
    response
}

/// **The stacked readout** (board 3, the dense pages' bar: FUNDS, then the
/// action's PRICE, CREDIT, CHARGE, WORK or REPAIRS, then AFTER; 328 x 48 as
/// drawn, three columns, 12 labels over 14 figures): the dark glass, its
/// 1-unit stroke, a hairline between the columns, each label in the
/// condensed 600 at +.14em in amber.dim over its figure in the mono, in its
/// own ink. Painted only: no press target, no pad stop.
pub fn readout(
    painter: &egui::Painter,
    rect: egui::Rect,
    columns: &[(&str, String, egui::Color32); 3],
) {
    painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(204));
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(51)),
        egui::StrokeKind::Inside,
    );
    let width = rect.width() / 3.0;
    for (i, (label, figure, ink)) in columns.iter().enumerate() {
        let left = rect.left() + width * i as f32;
        if i > 0 {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(left, rect.top() + 1.0),
                    egui::vec2(1.0, rect.height() - 2.0),
                ),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
        }
        let cell = egui::Rect::from_min_size(
            egui::pos2(left, rect.top()),
            egui::vec2(width, rect.height()),
        );
        let clip = painter.with_clip_rect(cell.shrink(1.0));
        let head = text(&clip, label, size::LABEL, Face::CondensedLight, 0.14, None);
        let value = text(&clip, figure, size::DATA, Face::Mono, 0.0, None);
        let top = rect.top() + (rect.height() - head.size().y - 1.0 - value.size().y) * 0.5;
        let x = left + 10.0;
        let below = top + head.size().y + 1.0;
        clip.galley(egui::pos2(x, top), head, colour(palette::AMBER_DIM));
        clip.galley(egui::pos2(x, below), value, *ink);
    }
}

/// **A 3D viewport's corner ticks and hint** (`touch.viewport.ticks`: the
/// drag lane's four corners, `length` long, 2 units of amber.dim; the hint,
/// "DRAG TO TURN", 14 condensed 600 at +.1em in amber.dim, centred
/// `hint_lift` above the foot). Painted only: the lane is a drag, no pad
/// stop.
pub fn viewport_ticks(painter: &egui::Painter, rect: egui::Rect, length: f32, hint_lift: f32) {
    let ink = colour(palette::AMBER_DIM);
    for (corner, dx, dy) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.left_bottom(), 1.0, -1.0),
        (rect.right_bottom(), -1.0, -1.0),
    ] {
        // The 2-unit stroke inside the corner, as the artboard's borders.
        let x = corner.x + dx;
        let y = corner.y + dy;
        let stroke = egui::Stroke::new(2.0, ink);
        painter.line_segment([egui::pos2(x, y), egui::pos2(x + dx * length, y)], stroke);
        painter.line_segment([egui::pos2(x, y), egui::pos2(x, y + dy * length)], stroke);
    }
    let hint = text(
        painter,
        "DRAG TO TURN",
        size::CHIP,
        Face::CondensedLight,
        0.1,
        None,
    );
    painter.galley(
        egui::pos2(
            rect.center().x - hint.size().x * 0.5,
            rect.bottom() - hint_lift - hint.size().y,
        ),
        hint,
        ink,
    );
}

/// The scroll cue's fade (`scroll.fade`): 24 deep, at an edge with more
/// beyond it.
pub const SCROLL_FADE: f32 = 24.0;
/// The fade's dark end, the panel's colour as KitParts draws it
/// (`rgba(6,6,8,.95)`), going to transparent away from the edge.
pub const SCROLL_FADE_INK: egui::Color32 = egui::Color32::from_rgba_premultiplied(6, 6, 8, 242);
/// The scroll bar (`scroll.bar`): 3 wide, amber, 2 in from the right.
pub const SCROLL_BAR_WIDTH: f32 = 3.0;
pub const SCROLL_BAR_INSET: f32 = 2.0;
/// How long the bar takes to fade out once the scroll stops, seconds.
pub const SCROLL_BAR_FADE: f64 = 0.6;

/// **What a scroll cue drew in the last pass**: the fades at the top and
/// the bottom (an edge with more beyond it), and the bar with its alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollCue {
    pub top: Option<egui::Rect>,
    pub bottom: Option<egui::Rect>,
    pub bar: Option<(egui::Rect, f32)>,
}

/// The cue's memory: the last offset seen and when it last moved.
#[derive(Clone, Copy)]
struct CueMotion {
    offset: f32,
    moved_at: f64,
}

/// **The scroll cue's parts** for a viewport `view` over content `content`
/// tall, scrolled `offset` down, the bar at `alpha`: the fade where more
/// lies beyond an edge (none at an end, none when it all fits), the bar's
/// place and length in proportion.
#[must_use]
pub fn scroll_cue_parts(view: egui::Rect, content: f32, offset: f32, alpha: f32) -> ScrollCue {
    let hidden = content - view.height();
    if hidden <= 0.5 {
        return ScrollCue::default();
    }
    let offset = offset.clamp(0.0, hidden);
    let top = (offset > 0.5)
        .then(|| egui::Rect::from_min_size(view.min, egui::vec2(view.width(), SCROLL_FADE)));
    let bottom = (offset < hidden - 0.5).then(|| {
        egui::Rect::from_min_max(
            egui::pos2(view.left(), view.bottom() - SCROLL_FADE),
            view.max,
        )
    });
    let bar = (alpha > 0.0).then(|| {
        let length = (view.height() * view.height() / content).max(SCROLL_FADE);
        let y = view.top() + (view.height() - length) * offset / hidden;
        let x = view.right() - SCROLL_BAR_INSET - SCROLL_BAR_WIDTH;
        (
            egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(SCROLL_BAR_WIDTH, length)),
            alpha,
        )
    });
    ScrollCue { top, bottom, bar }
}

/// A fade over `rect`, dark at its top (`dark_top`) or its bottom.
fn paint_fade(painter: &egui::Painter, rect: egui::Rect, dark_top: bool) {
    let (upper, lower) = if dark_top {
        (SCROLL_FADE_INK, egui::Color32::TRANSPARENT)
    } else {
        (egui::Color32::TRANSPARENT, SCROLL_FADE_INK)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), upper);
    mesh.colored_vertex(rect.right_top(), upper);
    mesh.colored_vertex(rect.right_bottom(), lower);
    mesh.colored_vertex(rect.left_bottom(), lower);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// The context key of a scroll cue's record (for the tests).
fn cue_key(id: egui::Id) -> egui::Id {
    id.with("touch-kit-scroll-cue")
}

/// **The scroll cue** (touch-kit-a.md, `scroll.fade` and `scroll.bar`;
/// KitParts' SCROLL CUE): over a scroll area's viewport `view`, after its
/// content, the 24 fade at each edge with more beyond it and the 3-wide
/// amber bar, shown while the offset moves and fading out over 600 ms.
/// Painted only: **the bar is no press target and no pad stop** (a finger
/// drags the content; the pad's right stick scrolls it). `id` keeps the
/// motion from pass to pass.
pub fn scroll_cue(
    ui: &egui::Ui,
    id: egui::Id,
    view: egui::Rect,
    content: f32,
    offset: f32,
) -> ScrollCue {
    let context = ui.ctx();
    let now = context.input(|i| i.time);
    let key = cue_key(id);
    let motion = context.data_mut(|d| {
        let seen = d.get_temp::<CueMotion>(key);
        let motion = match seen {
            // The first sight is no movement: a page opens with its bar hidden.
            None => CueMotion {
                offset,
                moved_at: f64::NEG_INFINITY,
            },
            Some(m) if (m.offset - offset).abs() > 0.25 => CueMotion {
                offset,
                moved_at: now,
            },
            Some(m) => m,
        };
        d.insert_temp(key, motion);
        motion
    });
    let since = now - motion.moved_at;
    let alpha = if since <= 0.0 {
        1.0
    } else {
        (1.0 - since / SCROLL_BAR_FADE).clamp(0.0, 1.0) as f32
    };
    let cue = scroll_cue_parts(view, content, offset, alpha);
    let painter = ui.painter_at(view);
    if let Some(rect) = cue.top {
        paint_fade(&painter, rect, true);
    }
    if let Some(rect) = cue.bottom {
        paint_fade(&painter, rect, false);
    }
    if let Some((rect, alpha)) = cue.bar {
        painter.rect_filled(rect, 0.0, colour(palette::AMBER).gamma_multiply(alpha));
        context.request_repaint();
    }
    context.data_mut(|d| d.insert_temp(key.with("drawn"), cue));
    cue
}

/// What the scroll cue `id` drew in the last pass (for the tests).
#[must_use]
pub fn scroll_cue_of(context: &egui::Context, id: egui::Id) -> Option<ScrollCue> {
    context.data(|d| d.get_temp::<ScrollCue>(cue_key(id).with("drawn")))
}

/// The context key of the page's pad start.
const PAGE_START: &str = "touch-kit-page-start";

/// **The pad's start on this page** (touch-kit-a.md, *Start*: a page's
/// first control, not the first tab): a page names it each pass, and the
/// host's first step with nothing focused lands on it
/// ([`page_start_of`], `UiHost::push_pad_step`) rather than on the first
/// widget egui's Tab finds, the strip's STARPORT.
pub fn page_start(context: &egui::Context, id: egui::Id) {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| d.insert_temp(egui::Id::new(PAGE_START), (id, pass)));
}

/// The page start named in the last pass, if one was.
#[must_use]
pub fn page_start_of(context: &egui::Context) -> Option<egui::Id> {
    let (id, pass) = context.data(|d| d.get_temp::<(egui::Id, u64)>(egui::Id::new(PAGE_START)))?;
    (pass + 1 == context.cumulative_pass_nr()).then_some(id)
}

/// **Every pressable widget of the last pass** (senses a click, enabled,
/// a positive rect as hit): its id and rect. What a page's test checks
/// against [`Frame::nopress`]; call it at the start of a pass.
#[must_use]
pub fn pressables(context: &egui::Context) -> Vec<(egui::Id, egui::Rect)> {
    context.viewport(|viewport| {
        viewport
            .prev_pass
            .widgets
            .layers()
            .flat_map(|(_, widgets)| widgets.iter())
            .filter(|w| w.enabled && w.sense.senses_click() && w.interact_rect.is_positive())
            .map(|w| (w.id, w.interact_rect))
            .collect()
    })
}

/// The displays every touch page is checked on, pixels and density: the
/// owner's phone (2772 x 1272 at 3.0), a 20:9 (2400 x 1080 at 2.625, 411 dp
/// tall) and a 16:10 tablet (1920 x 1200 at 2.0).
pub const DISPLAYS: [((u32, u32), f64); 3] = [
    ((2772, 1272), 3.0),
    ((2400, 1080), 2.625),
    ((1920, 1200), 2.0),
];

/// **A host as the touch shell makes one** on a display of this density:
/// takes touch, lays out on the fit frame. For the pages' tests.
#[must_use]
pub fn test_host(reference_height: f32, density: f64) -> super::super::UiHost {
    let mut host = super::super::UiHost::new();
    host.set_reference_height(reference_height);
    host.set_touch(true);
    host.set_display_density(density);
    host.fit_touch_frame();
    host
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))
    }

    /// The screen in points the fit frame gives a display of this size.
    fn fitted_screen(px: (u32, u32), density: f32) -> egui::Rect {
        let scale = super::super::fit_scale(px, super::super::FRAME, density);
        screen(px.0 as f32 / scale, px.1 as f32 / scale)
    }

    /// **The column per display**: on the owner's phone it is the screen
    /// (to a fraction); on a 20:9 the slack is even side margin; on a 16:10
    /// tablet the slack is the page's height, the bottom bar at the bottom.
    #[test]
    fn the_column_is_placed_per_display() {
        // The owner's phone, 2772 x 1272.
        let phone = Frame::place(fitted_screen((2772, 1272), 3.0));
        assert!((phone.column.width() - 960.0).abs() < 0.01);
        assert!(phone.column.left().abs() < 0.01);
        assert!(phone.extra() < 1.0, "{}", phone.extra());
        // 20:9 at 2400 x 1080: 977.8 x 440, margins either side.
        let wide = Frame::place(fitted_screen((2400, 1080), 2.625));
        assert!((wide.column.width() - 960.0).abs() < 0.01);
        let margin = wide.column.left() - wide.screen.left();
        assert!(margin > 8.0 && margin < 9.5, "{margin}");
        assert!((wide.screen.right() - wide.column.right() - margin).abs() < 0.01);
        assert!(wide.extra() < 0.01);
        // 16:10 at 1920 x 1200: 960 x 600, the page 160 taller.
        let tall = Frame::place(fitted_screen((1920, 1200), 2.0));
        assert!((tall.extra() - 160.0).abs() < 0.01, "{}", tall.extra());
        assert_eq!(tall.rect(24.0, 28.0, 10.0, 10.0).top(), 28.0);
        assert_eq!(tall.bottom_rect(24.0, 372.0, 120.0, 48.0).bottom(), 580.0);
        // Every display keeps the bottom bar's BACK inside the no-press edge.
        for frame in [phone, wide, tall] {
            let back = frame.bottom_rect(MARGIN, BAR_BUTTON_TOP, BACK_WIDTH, GLASS_HEIGHT);
            assert!(
                frame.nopress().contains_rect(back),
                "{back:?} {:?}",
                frame.nopress()
            );
        }
    }

    /// **The kit's sizes**: glass 48 x 80 at least, the primary 56 x 152,
    /// targets never under 48; BACK 120 x 48; the type's floor 14 to read.
    #[test]
    fn the_kit_sizes_are_the_boards() {
        assert_eq!(
            (Kind::Glass.height(), Kind::Glass.min_width()),
            (48.0, 80.0)
        );
        assert_eq!(
            (Kind::Primary.height(), Kind::Primary.min_width()),
            (56.0, 152.0)
        );
        assert_eq!(Kind::Danger.height(), 48.0);
        assert_eq!(Kind::DangerSolid.height(), 56.0);
        for kind in [Kind::Glass, Kind::Primary, Kind::Danger, Kind::DangerSolid] {
            assert!(kind.height() >= super::super::TARGET);
            assert!(kind.text_size() >= size::BODY);
        }
        assert_eq!((BACK_WIDTH, GLASS_HEIGHT), (120.0, 48.0));
    }

    /// **Every kind shows a pressed look** (finding 2: primary and danger
    /// showed none), and the pressed glass is the kit's white .18.
    #[test]
    fn every_kind_has_a_pressed_look() {
        for kind in [Kind::Glass, Kind::Primary, Kind::Danger, Kind::DangerSolid] {
            assert_ne!(
                look(kind, State::Rest),
                look(kind, State::Pressed),
                "{kind:?}"
            );
            assert_ne!(
                look(kind, State::Rest),
                look(kind, State::Disabled),
                "{kind:?}"
            );
        }
        assert_eq!(
            look(Kind::Glass, State::Pressed).fill,
            egui::Color32::from_white_alpha(46)
        );
        assert_eq!(
            look(Kind::Primary, State::Pressed).fill,
            colour(palette::AMBER_DIM)
        );
        assert_eq!(
            look(Kind::DangerSolid, State::Rest).fill,
            egui::Color32::from_rgb(0xE0, 0x39, 0x2B)
        );
    }

    /// A press on a kit button shows pressed while the pointer is down and
    /// acts on the release; disabled, it takes nothing.
    #[test]
    fn a_button_is_pressed_while_down_and_acts_on_release() {
        let context = egui::Context::default();
        super::super::super::install_theme(&context);
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(152.0, 56.0));
        let run = |events: Vec<egui::Event>, enabled: bool| {
            let mut out = (false, false);
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(screen(960.0, 440.0)),
                    events,
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        let r = button(
                            ui,
                            egui::Id::new("kit-test"),
                            rect,
                            "LAUNCH",
                            Kind::Primary,
                            enabled,
                        );
                        out = (r.is_pointer_button_down_on(), r.clicked());
                    });
                },
            );
            out
        };
        let at = rect.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        for enabled in [true, false] {
            run(vec![egui::Event::PointerMoved(at)], enabled);
            let (down, clicked) = run(vec![press(true)], enabled);
            assert_eq!((down, clicked), (enabled, false), "enabled {enabled}");
            let (_, clicked) = run(vec![press(false)], enabled);
            assert_eq!(clicked, enabled, "enabled {enabled}");
            run(vec![egui::Event::PointerGone], enabled);
        }
    }

    /// **The scroll cue**: the fade only at an edge with more beyond it
    /// (none at an end, none when the content fits), 24 deep; the bar 3
    /// wide in amber while the offset moves, gone 600 ms after it stops,
    /// and never a pressable.
    #[test]
    fn the_scroll_cue_fades_where_there_is_more_and_its_bar_is_no_target() {
        let context = egui::Context::default();
        super::super::super::install_theme(&context);
        let view = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(400.0, 240.0));
        // A pass at `time` showing `rows` 48 rows scrolled to `offset`;
        // answers the cue and the pressables of the pass before it.
        let run = |time: f64, rows: usize, offset: f32| {
            let mut cue = ScrollCue::default();
            let mut pressed = Vec::new();
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(screen(960.0, 440.0)),
                    time: Some(time),
                    ..Default::default()
                },
                |context| {
                    pressed = pressables(context);
                    egui::CentralPanel::default().show(context, |ui| {
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(view));
                        let shown = egui::ScrollArea::vertical()
                            .id_salt(rows)
                            .auto_shrink([false, false])
                            .max_height(view.height())
                            .vertical_scroll_offset(offset)
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .show(&mut child, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                for _ in 0..rows {
                                    ui.allocate_exact_size(
                                        egui::vec2(380.0, ROW_ONE),
                                        egui::Sense::hover(),
                                    );
                                }
                            });
                        cue = scroll_cue(
                            &child,
                            shown.id,
                            shown.inner_rect,
                            shown.content_size.y,
                            shown.state.offset.y,
                        );
                        assert_eq!(scroll_cue_of(context, shown.id), Some(cue));
                    });
                },
            );
            (cue, pressed)
        };
        // Twenty rows, 960 of content in a 240 view: 720 hidden.
        let (top, _) = run(0.0, 20, 0.0);
        assert!(top.top.is_none(), "nothing above at the top");
        let bottom = top.bottom.expect("more below at the top");
        assert_eq!(bottom.height(), SCROLL_FADE);
        assert!((bottom.bottom() - view.bottom()).abs() < 0.5, "{bottom:?}");
        assert!(top.bar.is_none(), "a page opens with its bar hidden");
        // It moves: both fades in the middle, the bar lit, at the right.
        let (middle, _) = run(0.1, 20, 360.0);
        assert!(middle.top.is_some() && middle.bottom.is_some());
        let (bar, alpha) = middle.bar.expect("the bar shows while it moves");
        assert_eq!((bar.width(), alpha), (SCROLL_BAR_WIDTH, 1.0));
        assert!((view.right() - bar.right() - SCROLL_BAR_INSET).abs() < 0.5);
        assert!(
            (bar.height() - 60.0).abs() < 0.5,
            "a quarter shown: {bar:?}"
        );
        assert!((bar.center().y - view.center().y).abs() < 0.5, "halfway");
        // At the end: the top fade only; the bar half gone 300 ms later,
        // gone at 600 ms, and never among the pressables.
        let (end, _) = run(0.2, 20, 720.0);
        assert!(end.top.is_some() && end.bottom.is_none(), "{end:?}");
        let (half, _) = run(0.5, 20, 720.0);
        let (_, alpha) = half.bar.expect("fading");
        assert!((alpha - 0.5).abs() < 0.01, "{alpha}");
        let (gone, pressed) = run(0.81, 20, 720.0);
        assert!(gone.bar.is_none(), "{gone:?}");
        assert!(
            pressed.iter().all(|(_, r)| !r.intersects(bar)),
            "the bar is no target: {pressed:?}"
        );
        // Four rows fit the view: no fade, no bar.
        run(1.0, 4, 0.0);
        let (fits, _) = run(1.1, 4, 0.0);
        assert_eq!(fits, ScrollCue::default());
    }

    /// **The stepper's parts**: 48, 72, 48, 8 apart, 184 in all, its right
    /// edge where asked; a hold earns nothing before 0.45 s, then one, and
    /// one more each 0.08 s.
    #[test]
    fn the_stepper_is_the_boards() {
        let [lower, value, higher] = stepper_rects(500.0, 100.0);
        assert_eq!(higher.right(), 500.0);
        assert_eq!(
            (lower.width(), value.width(), higher.width()),
            (48.0, 72.0, 48.0)
        );
        assert_eq!(value.left() - lower.right(), GAP);
        assert_eq!(higher.left() - value.right(), GAP);
        assert_eq!(higher.right() - lower.left(), STEPPER_WIDTH);
        assert_eq!(STEPPER_WIDTH, 184.0);
        assert_eq!((lower.center().y, lower.height()), (100.0, 48.0));
        assert_eq!(repeats_due(0.0), 0);
        assert_eq!(repeats_due(0.44), 0);
        assert_eq!(repeats_due(0.45), 1);
        assert_eq!(repeats_due(0.54), 2);
        assert_eq!(repeats_due(1.25), 11);
    }

    /// One stepper pass at `time` with these events: the step it answered,
    /// and whether anything holds the focus after it.
    fn stepper_pass(
        context: &egui::Context,
        time: f64,
        events: Vec<egui::Event>,
        lower: bool,
    ) -> (Option<i8>, bool) {
        let mut out = (None, false);
        let _ = context.run(
            egui::RawInput {
                screen_rect: Some(screen(960.0, 440.0)),
                time: Some(time),
                events,
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    out.0 = stepper(
                        ui,
                        egui::Id::new("kit-stepper"),
                        500.0,
                        100.0,
                        "60\u{b0}",
                        colour(palette::AMBER),
                        lower,
                        true,
                        true,
                    );
                });
                out.1 = context.memory(|m| m.focused().is_some());
            },
        );
        out
    }

    fn press_at(at: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        }
    }

    /// **A tap steps once, on its release; a hold repeats and its release
    /// adds none; a press that moves past the slop (a scroll) steps not at
    /// all; a closed end takes nothing; neither button takes the focus**
    /// (one pad stop: the row's).
    #[test]
    fn a_stepper_steps_on_a_tap_and_repeats_on_a_hold() {
        let [lower, _, higher] = stepper_rects(500.0, 100.0);
        // A tap on +: nothing while down, one step on the release.
        let context = egui::Context::default();
        super::super::super::install_theme(&context);
        let up = higher.center();
        stepper_pass(&context, 0.0, vec![egui::Event::PointerMoved(up)], true);
        assert_eq!(
            stepper_pass(&context, 0.1, vec![press_at(up, true)], true).0,
            None
        );
        let (step, focused) = stepper_pass(&context, 0.2, vec![press_at(up, false)], true);
        assert_eq!(step, Some(1));
        assert!(!focused, "a stepper's button takes no focus");
        // A hold on -: none before 0.45 s, then a step a pass while due.
        let context = egui::Context::default();
        super::super::super::install_theme(&context);
        let down = lower.center();
        stepper_pass(&context, 0.0, vec![egui::Event::PointerMoved(down)], true);
        let mut steps = 0;
        let mut t = 0.0;
        assert_eq!(
            stepper_pass(&context, t, vec![press_at(down, true)], true).0,
            None
        );
        while t < 1.0 {
            t += 0.02;
            if let (Some(by), _) = stepper_pass(&context, t, Vec::new(), true) {
                assert_eq!(by, -1);
                steps += 1;
            }
        }
        assert_eq!(steps, repeats_due(t - 0.0), "{t}");
        assert!(steps >= 7, "{steps}");
        assert_eq!(
            stepper_pass(&context, t + 0.02, vec![press_at(down, false)], true).0,
            None,
            "the release adds none"
        );
        // A press that moves 20 is a scroll: no step, held or released.
        let context = egui::Context::default();
        super::super::super::install_theme(&context);
        stepper_pass(&context, 0.0, vec![egui::Event::PointerMoved(up)], true);
        stepper_pass(&context, 0.1, vec![press_at(up, true)], true);
        let away = up + egui::vec2(0.0, 20.0);
        let mut any = false;
        for i in 0..50 {
            let events = if i == 0 {
                vec![egui::Event::PointerMoved(away)]
            } else {
                Vec::new()
            };
            any |= stepper_pass(&context, 0.12 + f64::from(i) * 0.02, events, true)
                .0
                .is_some();
        }
        any |= stepper_pass(&context, 1.2, vec![press_at(away, false)], true)
            .0
            .is_some();
        assert!(!any, "a scroll steps nothing");
        // The closed end: a press on - with no step lower takes nothing.
        let context = egui::Context::default();
        super::super::super::install_theme(&context);
        stepper_pass(&context, 0.0, vec![egui::Event::PointerMoved(down)], false);
        stepper_pass(&context, 0.1, vec![press_at(down, true)], false);
        assert_eq!(
            stepper_pass(&context, 0.2, vec![press_at(down, false)], false).0,
            None
        );
    }

    const NINE: [&str; 9] = [
        "STARPORT",
        "MERCNET",
        "CONTRACTS",
        "PERSONNEL",
        "MECHLAB",
        "HANGAR",
        "STORE",
        "REPAIR",
        "CO-OP",
    ];

    /// **The strip's tabs are the board's**: 94 x 48 at y 42, x = 24 +
    /// 102 i, the ninth ending at 934, every one inside the no-press edge on
    /// every display; the page under them from 104.
    #[test]
    fn the_strip_is_the_boards() {
        for (px, density) in DISPLAYS {
            let frame = Frame::place(fitted_screen(px, density as f32));
            for i in 0..9 {
                let rect = tab_rect(&frame, i);
                let x = rect.left() - frame.column.left();
                #[allow(clippy::cast_precision_loss)]
                let want = 24.0 + 102.0 * i as f32;
                assert!((x - want).abs() < 0.01, "{px:?} tab {i}: {x}");
                assert!((rect.width() - 94.0).abs() < 0.01 && (rect.height() - 48.0).abs() < 0.01);
                assert!((rect.top() - frame.screen.top() - 42.0).abs() < 0.01);
                assert!(frame.nopress().contains_rect(rect), "{px:?} tab {i}");
            }
            let last = tab_rect(&frame, 8);
            assert!((last.right() - frame.column.left() - 934.0).abs() < 0.01);
        }
        assert_eq!((NAME_ROW, TAB_ROW_BOTTOM, PAGE_TOP), (36.0, 96.0, 104.0));
        assert_eq!((UNREAD, UNREAD_GAP, TAB_CUT), (6.0, 4.0, 10.0));
    }

    /// **A tab answers its press; Down from any tab goes to the page's
    /// first control** (the kit's one focus override), not past the page to
    /// the bottom bar, which a step down from REPAIR, the eighth tab, finds
    /// by layout alone; a step down from a page control goes as any other.
    #[test]
    fn down_from_a_tab_goes_to_the_page() {
        use crate::pad_bindings::MenuNav;
        let (phone, density) = DISPLAYS[0];
        let mut host = test_host(720.0, density);
        let tabs: Vec<Tab<'_>> = NINE
            .iter()
            .enumerate()
            .map(|(i, label)| Tab {
                label,
                selected: i == 0,
                unread: i == 1,
                open: true,
            })
            .collect();
        let draw = |host: &mut crate::ui::UiHost| {
            let mut out = (None, egui::Id::NULL);
            host.run(phone, |context| {
                let frame = Frame::of(context);
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(context, |ui| {
                        out.0 = tab_strip(ui, &frame, &tabs);
                        // The page's first control under the first tab; a
                        // second lower and right; the bottom bar's BACK.
                        out.1 = button(
                            ui,
                            egui::Id::new("page-first"),
                            frame.rect(24.0, 120.0, 200.0, 48.0),
                            "FIRST",
                            Kind::Glass,
                            true,
                        )
                        .id;
                        button(
                            ui,
                            egui::Id::new("page-second"),
                            frame.rect(600.0, 220.0, 160.0, 48.0),
                            "SECOND",
                            Kind::Glass,
                            true,
                        );
                        bottom_bar(ui, frame, Some("BACK"));
                    });
            });
            out
        };
        draw(&mut host);
        let (_, first) = draw(&mut host);
        let tab = |i: usize| egui::Id::new(("touch-kit-tab", i));
        let walk = |host: &mut crate::ui::UiHost, from: egui::Id, step: MenuNav| {
            host.context().memory_mut(|m| m.request_focus(from));
            draw(host);
            host.push_pad_step(step);
            draw(host);
            host.context().memory(egui::Memory::focused)
        };
        for i in [0, 4, 7, 8] {
            assert_eq!(
                walk(&mut host, tab(i), MenuNav::Down),
                Some(first),
                "tab {i}"
            );
        }
        assert_eq!(walk(&mut host, tab(3), MenuNav::Right), Some(tab(4)));
        // From a page control the step is the host's own: down from SECOND
        // to the bottom bar, never back up to FIRST.
        let second = egui::Id::new("page-second");
        let down = walk(&mut host, second, MenuNav::Down);
        assert!(down.is_some() && down != Some(first), "{down:?}");
        assert!((0..9).all(|i| down != Some(tab(i))));
        // A press on the sixth tab answers 5.
        let at = tab_rect(&Frame::of(host.context()), 5).center();
        let mut pressed = None;
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![press_at(at, true)],
            vec![press_at(at, false)],
        ] {
            host.push_events(events);
            pressed = pressed.or(draw(&mut host).0);
        }
        assert_eq!(pressed, Some(5));
    }

    /// The ring sits 2 outside a separate control and inside a row.
    #[test]
    fn the_ring_goes_outside_or_inside() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(100.0, 48.0));
        assert_eq!(
            ring_rect(rect, Ring::Outside),
            (rect.expand(2.0), egui::StrokeKind::Outside)
        );
        assert_eq!(
            ring_rect(rect, Ring::Inside),
            (rect, egui::StrokeKind::Inside)
        );
    }
}
