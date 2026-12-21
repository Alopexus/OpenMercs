//! The design system, transcribed from
//! [the token sheet](../../../docs/design/tokens.md): P0's final sheet,
//! every value a number or a hex code, at a 1920 by 1080 frame. The client
//! builds the toolkit's look from these in full and never leaves it at a
//! default ([ADR 0021](../../../docs/decisions/0021-the-shell-ui-system.md)).
//! A screen that needs a value not on the sheet adds it to the sheet first,
//! then here.
//!
//! Sizes are pixels at 1080 lines; [`scale`] gives the factor for another
//! frame height, since the layout never rearranges between sizes.

/// A colour as the sheet writes it, straight alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Colour {
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// `rgba(255,255,255,alpha)`, which most of the glass is.
    #[must_use]
    pub const fn white(a: u8) -> Self {
        Self {
            r: 255,
            g: 255,
            b: 255,
            a,
        }
    }

    /// The same colour at another opacity, as a fraction of 255.
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// As `[r, g, b, a]`.
    #[must_use]
    pub const fn array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// The sheet's fractional alphas, as the nearest byte: `.78` is 199.
const fn alpha(fraction_hundredths: u16) -> u8 {
    ((fraction_hundredths as u32 * 255 + 50) / 100) as u8
}

/// Surfaces and ink.
pub mod palette {
    use super::{Colour, alpha};

    /// The base under the renderer's scene.
    pub const FIELD_BLACK: Colour = Colour::rgb(0x07, 0x08, 0x0A);
    /// Every panel.
    pub const PANEL_GLASS: Colour = Colour::rgba(6, 6, 8, alpha(78));
    /// Reading panes: the news body, the briefing, the debrief text.
    pub const PANEL_READ: Colour = Colour::rgba(6, 6, 8, alpha(85));
    /// The top and bottom bars, tabs at rest, the readout.
    pub const BAR_GLASS: Colour = Colour::rgba(0, 0, 0, alpha(80));
    /// The 1px panel border.
    pub const STROKE_GLASS: Colour = Colour::white(alpha(14));
    /// The 1px stroke on glass buttons and fields.
    pub const STROKE_CONTROL: Colour = Colour::white(alpha(20));
    pub const STROKE_HOVER: Colour = Colour::white(alpha(40));
    pub const ROW: Colour = Colour::white(alpha(4));
    pub const ROW_HOVER: Colour = Colour::white(alpha(8));
    /// Plus a 3px amber left bar and a 1px [`ROW_SELECTED_STROKE`].
    pub const ROW_SELECTED: Colour = Colour::rgba(242, 178, 51, alpha(10));
    pub const ROW_SELECTED_STROKE: Colour = Colour::rgba(242, 178, 51, alpha(40));
    pub const ROW_DISABLED: Colour = Colour::white(alpha(2));
    pub const DIVIDER: Colour = Colour::white(alpha(12));
    /// The gradient over the scene: transparent to this, over the top 120
    /// and bottom 160 pixels.
    pub const BACKDROP_DIM: Colour = Colour::rgba(0, 0, 0, alpha(45));

    /// Screen and panel titles, the selected row's title.
    pub const TEXT_TITLE: Colour = Colour::rgb(0xFF, 0xFF, 0xFF);
    /// Body and data.
    pub const TEXT: Colour = Colour::rgb(0xED, 0xE6, 0xD8);
    /// Descriptions.
    pub const TEXT_BODY: Colour = Colour::rgb(0xC9, 0xC0, 0xB0);
    /// Captions and mono footnotes.
    pub const TEXT_MUTED: Colour = Colour::rgb(0x9A, 0x8B, 0x74);
    pub const TEXT_DISABLED: Colour = Colour::rgb(0x6B, 0x5A, 0x48);
    /// The primary fill, selection, the readout figure, the reading body.
    pub const AMBER: Colour = Colour::rgb(0xF2, 0xB2, 0x33);
    /// Hover on amber, the unread dot, highlights, the selected 3D section.
    pub const AMBER_BRIGHT: Colour = Colour::rgb(0xFF, 0xD2, 0x6B);
    /// Section labels, readout labels, pressed amber.
    pub const AMBER_DIM: Colour = Colour::rgb(0xB0, 0x7A, 0x22);
    /// Text on amber fills.
    pub const ON_AMBER: Colour = Colour::rgb(0x1A, 0x14, 0x10);
    /// Credits, a positive balance after.
    pub const MONEY_POS: Colour = Colour::rgb(0x8F, 0xD1, 0x6A);
    /// Debits, a negative balance, wounded, destroyed.
    pub const MONEY_NEG: Colour = Colour::rgb(0xFF, 0x4B, 0x3A);
    /// The damage tint on the model, danger bars.
    pub const DANGER: Colour = Colour::rgb(0xE0, 0x39, 0x2B);

    /// The category bar, 4px on the left of item rows and slots.
    pub const ENERGY: Colour = Colour::rgb(0xF0, 0x78, 0x70);
    pub const BALLISTIC: Colour = Colour::rgb(0xE8, 0xC6, 0x5A);
    pub const MISSILE: Colour = Colour::rgb(0x8F, 0xC8, 0x79);
    pub const AMMO: Colour = Colour::rgb(0xE0, 0x39, 0x2B);
    pub const EQUIPMENT: Colour = Colour::rgb(0x9A, 0xA3, 0xAD);

    /// The crest until the player picks one, with a 3px amber ring.
    pub const CREST_PLACEHOLDER: Colour = Colour::rgb(0x1B, 0x22, 0x2C);
    /// The selected section's tint on the model, at `.55`.
    pub const SECTION_SELECTED: Colour = AMBER_BRIGHT.with_alpha(alpha(55));
    /// A damaged section's tint, at `.6`.
    pub const SECTION_DAMAGED: Colour = DANGER.with_alpha(alpha(60));
}

/// The frame.
pub mod frame {
    pub const WIDTH: f32 = 1920.0;
    pub const HEIGHT: f32 = 1080.0;
    pub const MARGIN: f32 = 32.0;
    pub const TOP_BAR: f32 = 72.0;
    pub const BOTTOM_BAR: f32 = 80.0;
    pub const CONTENT_TOP: f32 = 96.0;
    pub const CONTENT_BOTTOM: f32 = 976.0;
    /// Between panels.
    pub const GUTTER: f32 = 8.0;
    pub const PANEL_PADDING: f32 = 24.0;
    /// On panels 200 wide or narrower.
    pub const PANEL_PADDING_NARROW: f32 = 16.0;
    /// The smallest hit target; 32 is the absolute floor.
    pub const MIN_HIT: f32 = 36.0;
    /// The smallest type the player must read; 13 for a footnote.
    pub const MIN_TYPE: f32 = 14.0;
    pub const MIN_FOOTNOTE: f32 = 13.0;
    /// The backdrop's dim gradient: over the top and bottom this many
    /// pixels, from transparent to [`super::palette::BACKDROP_DIM`].
    pub const BACKDROP_TOP: f32 = 120.0;
    pub const BACKDROP_BOTTOM: f32 = 160.0;
    /// Corners are square everywhere but the toggle (14) and the slider's
    /// thumb (a circle).
    pub const RADIUS: f32 = 0.0;
    /// The reading pane's measure, in characters.
    pub const READING_MEASURE: usize = 68;
    /// The reading pane's padding, horizontal and vertical.
    pub const READING_PADDING: (i8, i8) = (56, 40);
    /// The amber line across the top of a screen's primary panel.
    pub const ACCENT_LINE: f32 = 2.0;
}

/// The factor for a frame of another height: the sheet's 1080 lines are
/// `1.0`, 1440p is `1.333`, the 720p floor is `0.667`.
#[must_use]
pub fn scale(frame_height: u32) -> f32 {
    frame_height as f32 / frame::HEIGHT
}

/// The three faces, from Google Fonts, embedded under their licences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// Barlow Condensed, 600 and 700; fallback Arial Narrow.
    Condensed,
    /// Barlow, 400 and 500; fallback Helvetica, Arial.
    Body,
    /// IBM Plex Mono, 400 and 500; fallback Menlo, Consolas. Figures are
    /// always tabular.
    Mono,
}

/// One row of the type ramp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeStyle {
    pub face: Face,
    pub weight: u16,
    /// Pixels at 1080 lines.
    pub size: f32,
    /// The line height, pixels at 1080 lines.
    pub line: f32,
    /// Letter-spacing as a fraction of the em.
    pub tracking: f32,
}

const fn style(face: Face, weight: u16, size: f32, line: f32, tracking: f32) -> TypeStyle {
    TypeStyle {
        face,
        weight,
        size,
        line,
        tracking,
    }
}

/// The type ramp.
pub mod type_ramp {
    use super::{Face, TypeStyle, style};

    /// The title screen; the brand word in amber.
    pub const DISPLAY: TypeStyle = style(Face::Condensed, 700, 200.0, 200.0, 0.02);
    /// The reading pane's headline.
    pub const HEADLINE: TypeStyle = style(Face::Condensed, 700, 44.0, 46.0, 0.02);
    pub const SCREEN_TITLE: TypeStyle = style(Face::Condensed, 700, 36.0, 36.0, 0.0);
    pub const PANEL_TITLE: TypeStyle = style(Face::Condensed, 700, 28.0, 28.0, 0.06);
    /// 700 when selected.
    pub const TAB: TypeStyle = style(Face::Condensed, 600, 20.0, 20.0, 0.04);
    pub const BUTTON: TypeStyle = style(Face::Condensed, 700, 20.0, 20.0, 0.10);
    pub const BUTTON_SMALL: TypeStyle = style(Face::Condensed, 600, 16.0, 16.0, 0.10);
    pub const BUTTON_INLINE: TypeStyle = style(Face::Condensed, 600, 14.0, 14.0, 0.10);
    /// In amber dim.
    pub const SECTION_LABEL: TypeStyle = style(Face::Condensed, 700, 20.0, 20.0, 0.08);
    /// In amber dim.
    pub const COLUMN_HEADER: TypeStyle = style(Face::Condensed, 600, 13.0, 13.0, 0.14);
    pub const STATUS_BADGE: TypeStyle = style(Face::Condensed, 600, 12.0, 12.0, 0.12);
    /// Title white when selected.
    pub const LIST_TITLE: TypeStyle = style(Face::Condensed, 700, 20.0, 22.0, 0.0);
    /// Amber, 68 characters to the line, paragraphs 16 apart.
    pub const BODY_READ: TypeStyle = style(Face::Body, 400, 21.0, 33.0, 0.0);
    pub const BODY: TypeStyle = style(Face::Body, 400, 17.0, 23.0, 0.0);
    /// In text body.
    pub const BODY_SMALL: TypeStyle = style(Face::Body, 400, 15.0, 20.0, 0.0);
    /// In text muted.
    pub const LIST_SUB: TypeStyle = style(Face::Mono, 400, 13.0, 16.0, 0.0);
    pub const DATA: TypeStyle = style(Face::Mono, 500, 18.0, 24.0, 0.0);
    pub const DATA_SMALL: TypeStyle = style(Face::Mono, 500, 16.0, 22.0, 0.0);
    /// **Proposed 2026-12-21**: a dense column's figure, a step under
    /// `DATA_SMALL`. Drawn only in the second candidate of the Starport
    /// page's columns, put to the owner in stills; nothing ships it yet.
    pub const DATA_DENSE: TypeStyle = style(Face::Mono, 500, 14.0, 19.0, 0.0);
    /// **Proposed 2026-12-21**: a dense column's detail line, a step under
    /// `LIST_SUB`, in text muted; as `DATA_DENSE`.
    pub const LIST_SUB_DENSE: TypeStyle = style(Face::Mono, 400, 12.0, 15.0, 0.0);
    /// Amber, or money negative.
    pub const READOUT: TypeStyle = style(Face::Mono, 500, 26.0, 26.0, 0.0);
    /// The stacked readout's balance line.
    pub const READOUT_BALANCE: TypeStyle = style(Face::Mono, 500, 30.0, 30.0, 0.0);
    /// In text muted.
    pub const FOOTNOTE: TypeStyle = style(Face::Mono, 400, 13.0, 19.0, 0.0);
    /// The paragraph gap in the reading pane.
    pub const READING_PARAGRAPH_GAP: f32 = 16.0;
    /// A reading pane's `\l` line, the page's title. Text title, capitals.
    pub const READING_TITLE: TypeStyle = style(Face::Condensed, 700, 32.0, 36.0, 0.03);
    /// A `\c` line: the sender, a centred section. Amber bright, capitals.
    pub const READING_HEADING: TypeStyle = style(Face::Condensed, 600, 18.0, 24.0, 0.12);
    /// A dossier field's label and an objective's badge. Amber dim,
    /// capitals; a field's value is `DATA_SMALL` in text.
    pub const READING_LABEL: TypeStyle = style(Face::Condensed, 600, 15.0, 22.0, 0.12);
    /// The dossier's label column.
    pub const READING_LABEL_WIDTH: f32 = 208.0;
}

/// The standard controls' anatomy.
pub mod controls {
    /// Eight tabs, centred in the top bar, chevron cut on both bottom
    /// corners.
    pub const TAB_WIDTH: f32 = 150.0;
    pub const TAB_HEIGHT: f32 = 48.0;
    pub const TAB_GAP: f32 = 4.0;
    pub const TAB_CUT: f32 = 12.0;
    /// The unread dot after a tab's label.
    pub const UNREAD_DOT: f32 = 8.0;

    /// The one primary button a screen may carry, for an action that
    /// spends money or time.
    pub const PRIMARY_HEIGHT: f32 = 52.0;
    pub const PRIMARY_PADDING_X: f32 = 28.0;
    pub const PRIMARY_CUT: f32 = 14.0;
    /// Glass buttons: 52 with the cut, 44 and 36 without.
    pub const GLASS_HEIGHTS: [f32; 3] = [52.0, 44.0, 36.0];
    /// The glass button's fill and its hover, as alphas of white.
    pub const GLASS_FILL: u8 = 15;
    pub const GLASS_FILL_HOVER: u8 = 31;
    pub const GLASS_FILL_PRESSED: u8 = 46;
    /// BACK is always glass, bottom left, this wide.
    pub const BACK_WIDTH: f32 = 160.0;
    /// The danger button's fill and stroke alphas, on money negative.
    pub const DANGER_FILL: u8 = 20;
    pub const DANGER_STROKE: u8 = 128;

    /// The funds readout, top right at (margin, 12).
    pub const READOUT_WIDTH: f32 = 300.0;
    pub const READOUT_HEIGHT: f32 = 48.0;
    pub const READOUT_TOP: f32 = 12.0;
    /// The base line under it: amber, or money negative when the balance
    /// shown is negative.
    pub const READOUT_BASELINE: f32 = 2.0;
    /// The stacked readout's padding.
    pub const READOUT_STACK_PADDING: (f32, f32) = (10.0, 14.0);

    /// List rows: two-line (a title and a mono sub), one-line data, and
    /// the store's parts.
    pub const ROW_TWO_LINE: f32 = 72.0;
    pub const ROW_DATA: f32 = 40.0;
    pub const ROW_STORE: f32 = 56.0;
    pub const ROW_SELECTED_BAR: f32 = 3.0;
    pub const CATEGORY_BAR: f32 = 4.0;

    pub const SLIDER_TRACK: f32 = 6.0;
    pub const SLIDER_THUMB: f32 = 20.0;
    pub const TOGGLE_WIDTH: f32 = 52.0;
    pub const TOGGLE_HEIGHT: f32 = 28.0;
    pub const TOGGLE_RADIUS: f32 = 14.0;
    pub const TOGGLE_KNOB: f32 = 20.0;
    pub const FIELD_HEIGHT: f32 = 44.0;
    pub const STEPPER: f32 = 28.0;
    pub const STEPPER_VALUE_WIDTH: f32 = 64.0;
    /// Stat and armour bars: 6 tall, 8 on stats.
    pub const BAR_HEIGHT: f32 = 6.0;
    pub const BAR_HEIGHT_STAT: f32 = 8.0;
    /// The status squares for a rating: 12 by 10, gap 2.
    pub const STATUS_SQUARE: (f32, f32) = (12.0, 10.0);
    pub const STATUS_SQUARE_GAP: f32 = 2.0;
    /// The keyboard focus ring, on every control.
    pub const FOCUS_RING: f32 = 2.0;
    pub const FOCUS_OFFSET: f32 = 2.0;
}

/// The reserved rectangle for the renderer's Mech, in frame pixels.
pub mod viewport {
    /// The lab's and the repair screen's centre column.
    pub const LAB_X: (f32, f32) = (624.0, 1296.0);
    pub const LAB_Y: (f32, f32) = (96.0, 976.0);
    /// The hangar's 3D column, at least this square.
    pub const HANGAR_MIN: f32 = 640.0;
    /// The Bridge: the lance stands in bays between these lines.
    pub const BRIDGE_BAYS_Y: (f32, f32) = (300.0, 680.0);
}

/// MechLab P2 details, recorded in the token sheet before the fidelity pass.
pub mod mechlab {
    pub const SECTION_CARD_HEIGHT: f32 = 214.0;
    pub const MASS_LINE_HEIGHT: f32 = 24.0;
    pub const CRITICAL_CELL_HEIGHT: f32 = 48.0;
    pub const INVENTORY_SCROLL_HEIGHT: f32 = 530.0;
}
