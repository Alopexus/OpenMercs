//! The original's cockpit HUD, drawn from its own art and layout.
//!
//! Everything here is `docs/behavior/hud.md` made to draw: the thirty-four
//! elements at their recovered rectangles, the weapon columns, the panes in
//! their opening modes, the readouts, the compass, the reticle, the target
//! boxes and the radar's cone and blips. It takes the same [`HudState`] the
//! host-designed overlay in [`crate::hud`] takes, plus the archive's art
//! through [`HudArt`] and the mission palette as 256 colours.
//!
//! **What is not the original's is said where it is drawn**: the radar's
//! pane holds the world's plan the client renders before the HUD (or a
//! black fill where no plan was rendered), the camera-view pane modes
//! hold the views the client renders the same way ([`view_panes`]), and
//! the shot marks are an instrument.
//!
//! Coordinates: the recovered rectangles are in a 320×200 space and scale
//! by `(width−1)/319` and `(height−1)/199`, as `0x1004AB26` and
//! `0x1004A7A0` do in 16.16. Colours are palette indices throughout, looked
//! up in the caller's table.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]

use mercs_assets::hud_art::{HudArt, HudFont, OVERLAY_SECTIONS, Shape};

use crate::hud::{
    Contact, ElementDraw, HudState, Lifecycle, Relation, ReticleKind, SECTIONS, SectionState,
    SpeedNeedle, TargetKind, TargetScreen, TargetState, WEAPON_SLOTS, WeaponPhase, WeaponState,
};
use crate::hud_canvas::{FramebufferCanvas, HudCanvas, Placement, Runs};
use crate::overlay::{Rect, bresenham};
use crate::raster::Framebuffer;

/// The design space the recovered rectangles are in.
pub const DESIGN_WIDTH: i32 = 320;
pub const DESIGN_HEIGHT: i32 = 200;

/// How many elements the table holds.
pub const ELEMENTS: usize = 34;

/// The compiled element rectangles at `0x1008F598`, `left top right bottom`
/// inclusive, before the cockpit record's overrides.
pub const ELEMENT_RECTS: [[i32; 4]; ELEMENTS] = [
    [13, 10, 80, 60],
    [260, 145, 312, 197],
    [258, 145, 309, 179],
    [214, 15, 256, 23],
    [214, 25, 256, 33],
    [214, 35, 256, 43],
    [214, 45, 256, 53],
    [214, 55, 256, 63],
    [214, 65, 256, 73],
    [214, 75, 256, 83],
    [268, 15, 319, 23],
    [268, 25, 319, 33],
    [268, 35, 319, 43],
    [268, 45, 319, 53],
    [268, 55, 319, 63],
    [268, 65, 319, 73],
    [268, 75, 319, 83],
    [10, 145, 61, 179],
    [10, 183, 70, 199],
    [30, 70, 300, 170],
    [30, 70, 300, 170],
    [55, 190, 120, 199],
    [258, 95, 309, 129],
    [250, 188, 273, 199],
    [122, 130, 199, 194],
    [144, 136, 177, 188],
    [10, 95, 61, 129],
    [5, 74, 80, 84],
    [115, 1, 205, 35],
    [10, 136, 70, 145],
    [0, 0, 20, 20],
    [71, 145, 122, 179],
    [132, 145, 183, 179],
    [193, 145, 244, 179],
];

/// The text origins at `0x1008F840`, as 16.16 fractions of the rectangle.
const TEXT_ORIGINS: [[i32; 2]; ELEMENTS] = [
    [0, 0],
    [0, 0],
    [0, 0],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0x11ec, 0x2148],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0x4000],
    [0, 0],
    [0x3333, 0x3333],
    [0, 0x8000],
    [0x3333, 0x4000],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
];

/// The six panes and the slots and opening modes the constructor gives
/// them: `(element, slot, mode)`.
pub const PANES: [(usize, usize, u8); 7] = [
    (2, 5, 1),
    (17, 7, 8),
    (22, 6, 9),
    (26, 4, 10),
    (31, 3, 0),
    (32, 2, 12),
    (33, 1, 13),
];

// Shape identifiers, at resolution index 0.
const CMPMKR1: u16 = 13;
const CMPMKR2: u16 = 16;
const CMPMKR3: u16 = 19;
const CMPMKR4: u16 = 22;
const COMPASS: u16 = 25;
const CRTDOWN: u16 = 28;
const CRTLFT: u16 = 31;
const CRTRGHT: u16 = 34;
const CRTUP: u16 = 37;
const MSGBAR: u16 = 52;
const NULLOBJ: u16 = 61;
const RCLGLOC: u16 = 70;
const RCLINOP: u16 = 76;
const RCLLOCK: u16 = 79;
const RCLNOLK: u16 = 82;
const RCLPLOC: u16 = 85;
const RCLTGT: u16 = 88;
const RETICLE: u16 = 91;
const RGPE: u16 = 94;
const RGPF: u16 = 97;
const RGPN: u16 = 100;
const RNP: u16 = 103;
const RRNP: u16 = 106;
const RRTGTNP: u16 = 109;
const RTGTGTE: u16 = 124;
const RTGTGTF: u16 = 127;
const RTGTGTN: u16 = 130;
const RTGTNP: u16 = 133;
const RTGTOFE: u16 = 136;
const RTGTOFF: u16 = 139;
const RTGTOFN: u16 = 142;
const RUSERGP: u16 = 145;
const TGTNP: u16 = 196;
const TGTOFFE: u16 = 199;
const TGTOFFF: u16 = 202;
const TGTOFFN: u16 = 205;
const VTGT_NP: u16 = 220;
const VTGT_NR: u16 = 223;

/// The four target-box corner shapes by relation: friendly, enemy, neutral
/// (`0x10033F9C`–`0x10033FFC`).
const TARGET_CORNERS: [[u16; 4]; 3] = [
    [151, 160, 169, 178],
    [154, 163, 172, 181],
    [157, 166, 175, 184],
];

// Palette indices the readouts write.
const TEXT_DEFAULT: u8 = 14;
const BAR_HIGH: u8 = 11;
const BAR_LOW: u8 = 3;
const BAR_EMPTY: u8 = 7;
const DESTROYED: u8 = 0xF3;
const OUTLINE_EMPTY: u8 = 8;
const REVERSE_TEXT: u8 = 6;
const BAND: u8 = 15;

/// The art and colours the draw needs beside the state.
pub struct HudArtRef<'a> {
    pub art: &'a HudArt,
    pub colours: &'a [[u8; 3]; 256],
    /// How far to magnify the art, or `None` for [`art_scale`]'s rule.
    /// The client fills it from `MERCS_HUD_SCALE` where that is set.
    pub scale: Option<f32>,
}

/// Draw the original's HUD over a finished frame, in `art`'s colours.
pub fn draw(target: &mut Framebuffer, state: &HudState, art: &HudArtRef<'_>) {
    let size = (target.width, target.height);
    let mut canvas = FramebufferCanvas::new(target, art.colours);
    draw_on(&mut canvas, size, state, art);
}

/// Draw the original's HUD through any canvas for a frame of `size` pixels.
/// The canvas resolves the colours; `art.colours` is not read here.
pub fn draw_on(
    canvas: &mut dyn HudCanvas,
    size: (u32, u32),
    state: &HudState,
    art: &HudArtRef<'_>,
) {
    let width = size.0 as i32;
    let height = size.1 as i32;
    let space = Space::new(width, height);
    let mut pen = Pen {
        canvas,
        font: &art.art.font,
        clip: None,
        scale: art.scale.unwrap_or_else(|| art_scale(art.art, height)),
    };
    let rects = element_rects(art.art, space);

    // **The message bar first, and outside every gate below.** The module
    // draws it from `0x1001C1C8`, not from the HUD pass, so it is not part of
    // a draw set: a dead Mech's screen still carries it, which is the whole
    // point of the line the mission's ending puts there.
    message_bar(&mut pen, art.art, width, height, &state.messages);

    // **And the Command Computer with it**, for the same reason: it is a panel
    // the player reads while the world carries on, not an element of a draw
    // set, so losing your Mech does not close the menu you were looking at.
    if let Some(menu) = &state.command_computer {
        command_computer(&mut pen, width, height, menu);
    }

    // **The HUD flag off**: the pass does not run at all.
    if !state.hud_on {
        return;
    }

    // **Element 20 in every set**: the non-running ones draw it first
    // (`0x10017707`) and the running one among the elements.
    if let Some(line) = &state.tracking {
        tracking_line(&mut pen, rects[20], line);
    }

    // A dead Mech draws nothing but the tracking text (`0x10017733`).
    if state.lifecycle == Lifecycle::Dead {
        return;
    }
    // **What the Enhanced HUD replaces** is left out under it (E8); the map
    // is the original's own screen and stays.
    let replaced = state.enhanced;
    let radar_shown = !replaced || state.radar_mode == 4;
    // **The start-up and shutdown sets** (`0x1001799E`): the radar and the
    // elements' own `+0xF0` or `+0xF8` methods, through the transitions the
    // client steps. Everything else — the readout, the objectives, the
    // compass, the reticle, the boxes — is the running set's alone. See
    // `docs/behavior/hud.md`, *The start-up and shutdown sets*.
    if state.lifecycle != Lifecycle::Running {
        if state.lifecycle == Lifecycle::Starting && state.show_weapons && !replaced {
            weapon_labels(&mut pen, &rects, state);
        }
        for (index, (element, slot, _)) in PANES.iter().enumerate().filter(|_| !replaced) {
            let own = rects[*element];
            match state.pane_draws[index] {
                ElementDraw::Hidden => {}
                // **Into the transition's rectangle**, with the element's
                // surface swapped for it, so the draw is confined there. Only
                // the target pane's is ever visible: the others' records are
                // zero. `0x10066734` draws the target pane itself, whatever
                // the element's mode.
                ElementDraw::At(rect) => {
                    let clip = pen.clip.replace(rect);
                    let mode = if *element == 17 {
                        8
                    } else {
                        state.pane_modes[index]
                    };
                    pane(&mut pen, art.art, rect, *slot, mode, state);
                    pen.clip = clip;
                }
                ElementDraw::Normal => {
                    if state.pane_blanked[index] && state.pane_modes[index] != 0 {
                        blank(&mut pen, art.art, own, state.snow_frame);
                    } else {
                        let mode = if *element == 17 {
                            8
                        } else {
                            state.pane_modes[index]
                        };
                        pane(&mut pen, art.art, own, *slot, mode, state);
                    }
                }
            }
        }
        if radar_shown {
            radar(&mut pen, art.art, space, state);
        }
        return;
    }

    if state.show_weapons && !replaced {
        weapon_columns(&mut pen, &rects, state);
    }
    for (index, (element, slot, _)) in PANES.iter().enumerate().filter(|_| !replaced) {
        // **A pane sensor damage blanks shows static.** Mode 0 is off and is
        // never blanked (`0x1003E946`).
        if state.pane_blanked[index] && state.pane_modes[index] != 0 {
            blank(&mut pen, art.art, rects[*element], state.snow_frame);
            continue;
        }
        pane(
            &mut pen,
            art.art,
            rects[*element],
            *slot,
            state.pane_modes[index],
            state,
        );
    }
    if !replaced {
        target_readout(&mut pen, rects[18], state);
    }
    // **The Enhanced HUD has its own objectives list** (the F12 list), so the
    // original's pane is not drawn under it, as the panes round it are not.
    if let (Some(objectives), false) = (&state.objectives, replaced) {
        objectives_pane(&mut pen, rects[19], objectives);
    }
    if state.autopilot {
        pen.text_at(rects[21].x, rects[21].y, "AUTOPILOT", TEXT_DEFAULT);
    }
    // Not under the Enhanced HUD: its weapon table stands there, and its own
    // word is over its speed bar.
    if state.masc && !replaced {
        pen.text_at(rects[23].x, rects[23].y, "MASC", TEXT_DEFAULT);
    }
    // **The kills line** (`0x10069512`), a net game's alone.
    if let Some(kills) = state.kills {
        pen.text_at(
            rects[29].x,
            rects[29].y,
            &format!("Kills: {kills}"),
            TEXT_DEFAULT,
        );
    }

    if !replaced {
        compass(&mut pen, art.art, rects[28], state);
    }
    // The overlay pass (`0x10032F05`): the reticle with targeting on, the
    // boxes with the target box on.
    if state.targeting && !replaced {
        reticle(&mut pen, art.art, state);
        lock_on_flourish(&mut pen, state);
    }
    if state.target_box && !replaced {
        target_box(&mut pen, art.art, space, state);
    }
    if radar_shown {
        radar(&mut pen, art.art, space, state);
    }

    // The shot marks are an instrument, kept from the host overlay.
    for (x, y) in state.shot_marks.iter().flatten().copied() {
        let arm = 4 * space.scale_int();
        pen.line((x - arm, y), (x + arm, y), 3);
        pen.line((x, y - arm), (x, y + arm), 3);
    }
}

/// **What the original HUD draws at a place in the world**, alone (wave 5,
/// B9: Classic's HUD in a headset): the reticle at the aim, the lock-on
/// flourish closing onto the target, the target box's corners (or the
/// nav point's shape) round the target, the edge marker of one off the
/// frame, and the shot marks, each under the gate [`draw_on`] draws it
/// under and in the same order. A headset draws these per eye, at the
/// world's depth, and everything else on a plane ahead
/// ([`draw_on`] with these left out of the state): a mark on a plane ten
/// metres out would stand off a target hundreds of metres away, and differ
/// between the eyes.
///
/// `size` is the frame the marks are scaled for (the shot marks' arms, and
/// the art where `art.scale` is `None`); `clip` confines them, an eye's
/// rectangle of a frame that holds both.
pub fn draw_marks_on(
    canvas: &mut dyn HudCanvas,
    size: (u32, u32),
    state: &HudState,
    art: &HudArtRef<'_>,
    clip: Option<Rect>,
) {
    let space = Space::new(size.0 as i32, size.1 as i32);
    let mut pen = Pen {
        canvas,
        font: &art.art.font,
        clip,
        scale: art
            .scale
            .unwrap_or_else(|| art_scale(art.art, size.1 as i32)),
    };
    if !state.hud_on || state.lifecycle != Lifecycle::Running || state.enhanced {
        return;
    }
    if state.targeting {
        reticle(&mut pen, art.art, state);
        lock_on_flourish(&mut pen, state);
    }
    if state.target_box {
        target_box(&mut pen, art.art, space, state);
    }
    for (x, y) in state.shot_marks.iter().flatten().copied() {
        let arm = 4 * space.scale_int();
        pen.line((x - arm, y), (x + arm, y), 3);
        pen.line((x, y - arm), (x, y + arm), 3);
    }
}

/// How far the art is magnified for a frame: the frame's height over the
/// height its resolution variant is authored for.
///
/// **A host rule; the original has none.** Its shapes and glyphs are
/// blitted at their stored size, and the three variants — 320×200,
/// 640×480 and 1024×768 — are authored so that each looks right at its
/// own display size, while the element rectangles scale continuously with
/// the frame. Between the variants that leaves the art small inside boxes
/// laid out for a larger frame, and above the last variant it only gets
/// worse: the `K` font is the same fourteen pixels tall as the `6` one,
/// so at 1920×1080 unscaled text would be under half the share of the
/// frame it holds at 1024×768.
///
/// So the art is magnified by `frame_height / variant_height`, which
/// makes the HUD read at any frame size exactly as it reads at the size
/// its variant was drawn for. It is 1.0 at 640×480 and 1024×768, the two
/// sizes the original could show, so it changes nothing there.
/// `MERCS_HUD_SCALE` overrides it; `1` is the original's own unscaled
/// blit.
#[must_use]
pub fn art_scale(art: &HudArt, frame_height: i32) -> f32 {
    let authored = mercs_assets::hud_art::RESOLUTION_TABLE
        .get(art.resolution)
        .map_or(479, |row| row.1) as f32
        + 1.0;
    (frame_height as f32 / authored).max(1.0)
}

/// The frame's scale against the design space.
#[derive(Debug, Clone, Copy)]
pub struct Space {
    pub width: i32,
    pub height: i32,
    pub scale_x: f32,
    pub scale_y: f32,
}

impl Space {
    #[must_use]
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            scale_x: (width - 1) as f32 / (DESIGN_WIDTH - 1) as f32,
            scale_y: (height - 1) as f32 / (DESIGN_HEIGHT - 1) as f32,
        }
    }

    /// A design rectangle (`left top right bottom` inclusive) on the frame.
    #[must_use]
    pub fn rect(&self, design: [i32; 4]) -> Rect {
        let left = (design[0] as f32 * self.scale_x).floor() as i32;
        let top = (design[1] as f32 * self.scale_y).floor() as i32;
        let right = (design[2] as f32 * self.scale_x).floor() as i32;
        let bottom = (design[3] as f32 * self.scale_y).floor() as i32;
        Rect::new(left, top, right - left + 1, bottom - top + 1)
    }

    fn scale_int(&self) -> i32 {
        (self.scale_y.round() as i32).max(1)
    }
}

/// Every element's rectangle on the frame: the cockpit record's nineteen
/// overrides first, the compiled table for the rest.
#[must_use]
pub fn element_rects(art: &HudArt, space: Space) -> [Rect; ELEMENTS] {
    let mut rects = [Rect::new(0, 0, 0, 0); ELEMENTS];
    for (index, rect) in rects.iter_mut().enumerate() {
        let design = match art.cockpit.elements.get(index) {
            Some(&[x, y, w, h]) if w > 0 && h > 0 => [
                i32::from(x),
                i32::from(y),
                i32::from(x) + i32::from(w) - 1,
                i32::from(y) + i32::from(h) - 1,
            ],
            _ => ELEMENT_RECTS[index],
        };
        *rect = space.rect(design);
    }
    rects
}

/// An element's text origin: the rectangle's corner plus its fraction.
fn text_origin(element: usize, rect: Rect) -> (i32, i32) {
    let [fx, fy] = TEXT_ORIGINS[element];
    (
        rect.x + ((rect.width as i64 * fx as i64) >> 16) as i32,
        rect.y + ((rect.height as i64 * fy as i64) >> 16) as i32,
    )
}

/// The drawing primitives over the overlay, in palette indices.
struct Pen<'a> {
    /// Where the pen's primitives land. See [`crate::hud_canvas`].
    canvas: &'a mut dyn HudCanvas,
    font: &'a HudFont,
    /// The element surface a draw is confined to, where it has one.
    ///
    /// The original does not draw an element on the frame: every element
    /// carries a surface at `+0xA4` — its own rectangle — and the blits
    /// and fills that make it up take that surface and are clipped by it.
    /// The compass is the element where it shows, because its art is a
    /// full 360 degrees of strip, over three times the rectangle wide;
    /// unclipped it covers the frame. `None` is the whole frame.
    clip: Option<Rect>,
    /// How many frame pixels one pixel of the art variant covers. See
    /// [`art_scale`].
    scale: f32,
}

impl Pen<'_> {
    /// A line, handed to the canvas as horizontal runs.
    ///
    /// Unclipped it is Bresenham. **Clipped it is a different walk**, a step
    /// along the longer axis with the shorter interpolated, which the pen has
    /// always used for the rare clipped line and which picks different pixels
    /// from Bresenham on some slopes; both are kept as they were.
    fn line(&mut self, from: (i32, i32), to: (i32, i32), colour: u8) {
        let clip = self.clip;
        let canvas = &mut *self.canvas;
        let mut runs = Runs::default();
        match clip {
            None => bresenham(from, to, |x, y| runs.push(canvas, x, y, colour, clip)),
            Some(_) => {
                let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
                for step in 0..=steps {
                    let (x, y) = if steps == 0 {
                        from
                    } else {
                        (
                            from.0 + (to.0 - from.0) * step / steps,
                            from.1 + (to.1 - from.1) * step / steps,
                        )
                    };
                    runs.push(canvas, x, y, colour, clip);
                }
            }
        }
        runs.finish(canvas, colour, clip);
    }

    fn fill(&mut self, rect: Rect, colour: u8) {
        self.canvas.span(rect, colour, self.clip);
    }

    /// A one-pixel outline inside the rectangle. **Not clipped**, as the
    /// overlay's stroke it replaced was not.
    fn outline(&mut self, rect: Rect, colour: u8) {
        if rect.width <= 0 || rect.height <= 0 {
            return;
        }
        let right = rect.x + rect.width - 1;
        let bottom = rect.y + rect.height - 1;
        self.canvas
            .span(Rect::new(rect.x, rect.y, rect.width, 1), colour, None);
        self.canvas
            .span(Rect::new(rect.x, bottom, rect.width, 1), colour, None);
        self.canvas
            .span(Rect::new(rect.x, rect.y, 1, rect.height), colour, None);
        self.canvas
            .span(Rect::new(right, rect.y, 1, rect.height), colour, None);
    }

    /// A line of text's height on the frame, which is the font's own
    /// height magnified. Callers step by this between rows.
    fn line_height(&self) -> i32 {
        self.magnify(self.font.height as i32).max(1)
    }

    /// A length in art pixels, in frame pixels.
    fn magnify(&self, length: i32) -> i32 {
        (length as f32 * self.scale).round() as i32
    }

    /// Text in the archive font, as `0x1007FBE4` advances it, magnified by
    /// [`art_scale`]; returns the width drawn.
    fn text_at(&mut self, x: i32, y: i32, text: &str, colour: u8) -> i32 {
        let height = self.font.height as i32;
        let mut pen = x;
        for byte in text.bytes() {
            let Some((width, _)) = self.font.glyphs.get(usize::from(byte)) else {
                continue;
            };
            let width = *width as i32;
            let (drawn_w, drawn_h) = (self.magnify(width).max(1), self.magnify(height).max(1));
            self.canvas.glyph(
                self.font,
                byte,
                Rect::new(pen, y, drawn_w, drawn_h),
                self.scale,
                colour,
                self.clip,
            );
            pen += drawn_w;
        }
        pen - x
    }

    fn text_width(&self, text: &str) -> i32 {
        text.bytes()
            .filter_map(|byte| self.font.glyphs.get(usize::from(byte)))
            .map(|(width, _)| self.magnify(*width as i32).max(1))
            .sum()
    }

    /// A shape at a point: the frame lands at `point + (left, top)`, which
    /// centres a shape whose bounds straddle zero.
    fn blit(&mut self, shape: &Shape, x: i32, y: i32) {
        let frame = &shape.frame;
        let origin_x = x + self.magnify(frame.left);
        let origin_y = y + self.magnify(frame.top);
        let width = self.magnify(frame.width as i32).max(1);
        let height = self.magnify(frame.height as i32).max(1);
        self.canvas.shape(
            shape,
            Rect::new(origin_x, origin_y, width, height),
            Placement::Magnified {
                origin: (origin_x, origin_y),
                scale: self.scale,
            },
            None,
            self.clip,
        );
    }

    /// A shape by its top-left corner, whatever its bounds.
    fn blit_corner(&mut self, shape: &Shape, x: i32, y: i32) {
        let frame = &shape.frame;
        self.blit(
            shape,
            x - self.magnify(frame.left),
            y - self.magnify(frame.top),
        );
    }

    /// A shape stretched to a rectangle, sampling each axis on its own.
    ///
    /// [`Self::blit`] magnifies by the single [`art_scale`] factor, which is
    /// what every other piece of HUD art wants. The message bar's plate is
    /// the exception, because the original's screen **is** one of the three
    /// authored sizes and its plate is exactly as wide as it — so at an
    /// arbitrary window width the faithful result is a plate that still spans
    /// the frame, not one 88% of the way across it.
    fn blit_stretched(&mut self, shape: &Shape, x: i32, y: i32, width: i32, height: i32) {
        let frame = &shape.frame;
        if width <= 0 || height <= 0 || frame.width == 0 || frame.height == 0 {
            return;
        }
        self.canvas.shape(
            shape,
            Rect::new(x, y, width, height),
            Placement::Stretched,
            None,
            self.clip,
        );
    }

    /// `0x10029FCB`: a horizontal bar with a lighter top and a darker
    /// bottom line, `colour − 1` and `colour − 2` on its upper and lower
    /// quarters.
    ///
    /// Drawn as the three bands its rows fall into — the same pixels as a
    /// line a row, which is how the original loops, in three spans.
    fn bar(&mut self, x: i32, y: i32, width: i32, height: i32, colour: u8) {
        if width <= 0 || height <= 0 {
            return;
        }
        let quarter = (height / 2) / 2;
        let bottom = quarter.max(height - quarter.max(1));
        let clip = self.clip;
        for (from, to, shade) in [
            (0, quarter, colour.wrapping_sub(1)),
            (quarter, bottom, colour),
            (bottom, height, colour.wrapping_sub(2)),
        ] {
            if to > from {
                self.canvas
                    .span(Rect::new(x, y + from, width, to - from), shade, clip);
            }
        }
    }

    /// `0x10029E41` as the gauges call it: the standing bar **grown
    /// upward** from its base row, which is how the speed needle and the
    /// jets' fuel are drawn (the original's loop runs each line from `y`
    /// to `y - h`, so it covers `h + 1` rows ending on `y`).
    fn column_up(&mut self, x: i32, base_y: i32, width: i32, height: i32, colour: u8) {
        self.column(x, base_y - height, width, height + 1, colour);
    }

    /// `0x10029E41`: the same bar standing up, in the three bands its
    /// columns fall into.
    fn column(&mut self, x: i32, y: i32, width: i32, height: i32, colour: u8) {
        if width <= 0 || height <= 0 {
            return;
        }
        let quarter = (width / 2) / 2;
        let right = quarter.max(width - quarter.max(1));
        let clip = self.clip;
        for (from, to, shade) in [
            (0, quarter, colour.wrapping_sub(1)),
            (quarter, right, colour),
            (right, width, colour.wrapping_sub(2)),
        ] {
            if to > from {
                self.canvas
                    .span(Rect::new(x + from, y, to - from, height), shade, clip);
            }
        }
    }
}

fn name_str(name: &[u8]) -> &str {
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    std::str::from_utf8(&name[..end]).unwrap_or("")
}

/// The fourteen weapon slots (`0x1006B8A0`): the name, its rounds, in the
/// state's colour, outlined when selected.
fn weapon_columns(pen: &mut Pen<'_>, rects: &[Rect; ELEMENTS], state: &HudState) {
    for (index, weapon) in state.weapons.iter().enumerate().take(WEAPON_SLOTS) {
        if !weapon.present {
            continue;
        }
        let element = 3 + index;
        let rect = rects[element];
        let colour = weapon_colour(weapon);
        let (x, y) = text_origin(element, rect);
        let name = name_str(&weapon.name);
        let text = match weapon.rounds {
            Some(rounds) => format!("{name} {rounds}"),
            None => name.to_owned(),
        };
        pen.text_at(x, y, &text, colour);
        if weapon.selected {
            pen.outline(rect, colour);
        }
    }
}

/// **The start-up's weapon slots** (`0x1006BAE9`): the label alone — the
/// class name, at the element's corner (the draw passes `0, 0`, not the text
/// origin), in the text table's own 14 — for each slot whose period the
/// mission clock has passed. No rounds, no phase colour, no outline.
fn weapon_labels(pen: &mut Pen<'_>, rects: &[Rect; ELEMENTS], state: &HudState) {
    for (index, weapon) in state.weapons.iter().enumerate().take(WEAPON_SLOTS) {
        if !weapon.present || !state.weapon_labels[index] {
            continue;
        }
        let rect = rects[3 + index];
        pen.text_at(rect.x, rect.y, name_str(&weapon.name), TEXT_DEFAULT);
    }
}

/// **Element 20's tracking line** (`0x10068FA2`–`0x10069046`): at the
/// element's text origin, `Tracking: %s %s` with the name and `(dead)` or an
/// empty string, in 11 unless the actor is a friend. The element's
/// network-only lines — the regeneration prompt, the wait for remote players
/// and the communication menu — are not drawn.
fn tracking_line(pen: &mut Pen<'_>, rect: Rect, line: &crate::hud::TrackingLine) {
    let (x, y) = text_origin(20, rect);
    let colour = if line.relation == Relation::Friendly {
        TEXT_DEFAULT
    } else {
        BAR_HIGH
    };
    let dead = if line.dead { "(dead)" } else { "" };
    let text = format!("Tracking: {} {dead}", name_str(&line.name));
    pen.text_at(x, y, &text, colour);
}

/// The slot's colour by its phase and group (`0x1006B904`–`0x1006B97C`).
fn weapon_colour(weapon: &WeaponState) -> u8 {
    match weapon.phase {
        WeaponPhase::Absent => 8,
        WeaponPhase::Ready => match weapon.group {
            0 => 14,
            1 => 0xFE,
            2 => 3,
            3 => 5,
            _ => 7,
        },
        WeaponPhase::Firing => 14,
        WeaponPhase::Recycling => 11,
    }
}

/// One pane in its opening mode (`0x1003E925`'s table).
fn pane(pen: &mut Pen<'_>, art: &HudArt, rect: Rect, slot: usize, mode: u8, state: &HudState) {
    match mode {
        1 => wireframe(pen, art, rect, &state.sections),
        2 => damage_bars(pen, rect, &state.sections),
        8 => target_pane(pen, art, rect, state),
        9 => speed_pane(pen, rect, state),
        10 => altitude_pane(pen, rect, state),
        11 => heat_bar(pen, rect, state),
        12 => heat_dial(pen, rect, state),
        13 => heat_rate(pen, rect, state),
        // Modes 3 to 7 — the rear, own and down views, the map pane and
        // the weapon view — are rendered into the pane by the client before
        // the HUD draws, through [`view_panes`]; on an accelerated device
        // the original draws nothing else for them. Mode 0 is blank.
        _ => {}
    }
    let _ = slot;
}

/// **The blank**, `0x1003F218` for a pane and `0x100666F3` for the target
/// pane: the image table's entry 0 blitted at the element surface's corner
/// (`0x10017DD0` → `0x10025987(surface, 0, 0, 0)`), which is `SNOWCLR`, the
/// cockpit world's one `ANM2`. Nothing else — no fill and no outline; the
/// shape is opaque and pane-sized, and the surface clips what it overhangs.
/// See `docs/behavior/hud.md`, *What a blank pane shows*.
fn blank(pen: &mut Pen<'_>, art: &HudArt, rect: Rect, frame: usize) {
    let Some(shape) = art.snow.get(frame % art.snow.len().max(1)) else {
        return;
    };
    let clip = pen.clip.replace(rect);
    pen.blit_corner(shape, rect.x, rect.y);
    pen.clip = clip;
}

/// The panes whose mode is a camera view or the map, as `(mode, rect)`,
/// for the client to render into before the HUD draws over them, less any
/// pane sensor damage has blanked this frame.
#[must_use]
pub fn view_panes(
    art: &HudArt,
    space: Space,
    modes: &[u8; crate::hud::PANE_COUNT],
    blanked: &[bool; crate::hud::PANE_COUNT],
) -> Vec<(u8, Rect)> {
    let rects = element_rects(art, space);
    PANES
        .iter()
        .zip(modes)
        .zip(blanked)
        .filter(|((_, mode), blank)| (3..=8).contains(*mode) && !**blank)
        .map(|(((element, _, _), mode), _)| (*mode, rects[*element]))
        .collect()
}

/// `0x10060F93`: the wireframe centred in the pane, and each overlay
/// repainted in its section's damage colour.
///
/// **How the original colours a section**: it blits the *same* wireframe
/// shape a second time, clipped to the overlay's rectangle and offset back
/// by that rectangle's origin, with the device's palette entry 6 — the
/// shape's own ink — remapped to the damage colour for the duration
/// (`0x100611D9`–`0x10061237`, `0x1007DFA0` either side of the blit). So
/// the silhouette is drawn once in 6 and each damaged section is drawn
/// over itself in 11, 3 or 0. This paints the shape's ink inside the
/// overlay instead, which is the same picture.
///
/// **Both overlays of a section take the same colour.** The fifteen
/// rectangles are a front and a rear for seven sections and one for the
/// head, but the original computes a front level and a rear level and
/// colours every overlay of the section with the **larger** of them
/// (`0x10061181`–`0x1006119A`); the parity of the overlay does not enter.
fn wireframe(pen: &mut Pen<'_>, art: &HudArt, rect: Rect, sections: &[SectionState; SECTIONS]) {
    let Some(shape) = art.wireframe() else {
        return;
    };
    // **The magnified size**, since the blit below is magnified too; the
    // frame is centred in the element (`0x10060ABA`) and the overlays are
    // percentages of it (`0x10060B90`, `round(v * frame / 100)`).
    let (source_w, source_h) = (shape.width(), shape.height());
    let w = pen.magnify(source_w);
    let h = pen.magnify(source_h);
    let frame_x = rect.x + (rect.width - w) / 2;
    let frame_y = rect.y + (rect.height - h) / 2;
    pen.blit_corner(shape, frame_x, frame_y);
    // **The overlays are pixels of the base wireframe, not percentages.**
    // `0x1006095C` opens the shape at its bare identifier and divides each
    // value by *that* size (`0x10060B97`), then `0x1004AA30` multiplies by
    // the drawn frame's; so a value travels from the 320×200 figure's grid
    // to whatever variant is on screen. Dividing by 100 instead, which is
    // what this client did, put every overlay at about a third of its size
    // in the top-left corner of the figure.
    let (base_w, base_h) = art.wireframe_base;
    if base_w == 0 || base_h == 0 {
        return;
    }
    let scale_x = |value: i32| ((value * w) as f32 / base_w as f32 + 0.5).floor() as i32;
    let scale_y = |value: i32| ((value * h) as f32 / base_h as f32 + 0.5).floor() as i32;
    for (index, overlay) in art.layout.overlays.iter().enumerate() {
        let [ox, oy, ow, oh] = *overlay;
        if ow <= 0 || oh <= 0 {
            continue;
        }
        let section = usize::from(OVERLAY_SECTIONS[index]) - 1;
        let Some(colour) = overlay_colour(&sections[section]) else {
            continue;
        };
        let x = frame_x + scale_x(ox);
        let y = frame_y + scale_y(oy);
        let width = scale_x(ow);
        let height = scale_y(oh);
        // The figure's own ink, sampled from its origin over the overlay's
        // rectangle and clamped at its edge, in the section's colour.
        pen.canvas.shape(
            shape,
            Rect::new(x, y, width, height),
            Placement::Magnified {
                origin: (frame_x, frame_y),
                scale: pen.scale,
            },
            Some(colour),
            pen.clip,
        );
    }
}

/// A section's damage level, 0 at full and 15 at nothing
/// (`0x100610DD`–`0x1006119A` for the displays, `0x10021376` for the number).
///
/// **The divisor is no longer a stand-in.** This used to measure each facing
/// against what the section was built with, because the nibble the original
/// divides by had been read as a critical count and no source for it was
/// known. It is the section metadata word's own **authored reference** — the
/// low nibble the front's and bits 4 through 7 the rear's — and the whole
/// expression is now `mercs_sim::damage::damage_appearance_level`, computed
/// from the chassis record and carried here in
/// [`SectionState::damage_level`]. See `docs/behavior/damage-resolution.md`,
/// *The damage appearance*.
#[must_use]
pub fn section_level(section: &SectionState) -> u8 {
    section.damage_level.min(15)
}

/// The flat colour the **target pane** paints a section's geometry in
/// (`0x1001B1FE`–`0x1001B297`, reached when the render mode
/// `[0x1009E944]` is 3).
///
/// Display mode 1 of the target pane — which is the mode it opens in,
/// `[0x100A0544]` being 1 in the image — sets that render mode, and the
/// face submission then takes a **flat palette index in place of the
/// face's texture**, chosen from the node's own damage level: below 1 it
/// is `4 + 3`, below 12 `0 + 3`, and otherwise `8 + 3`. So an untouched
/// section is **7**, the blue ramp's brightest, a damaged one **3**,
/// amber, and a badly damaged one **11**, red — the same three bands the
/// wireframe's overlays use, with blue where the wireframe leaves its own
/// ink. A node the flags give no section is **8**.
#[must_use]
pub fn target_shade_colour(section: &SectionState) -> u8 {
    if section.destroyed {
        return BAR_HIGH;
    }
    match section_level(section) {
        level if level >= 12 => BAR_HIGH,
        level if level >= 1 => BAR_LOW,
        _ => 7,
    }
}

/// The colour a node with no section tag takes in the target pane
/// (`0x1001B29C`).
pub const TARGET_SHADE_UNTAGGED: u8 = 8;

/// The colour a node flagged `0x200` takes in the target pane: every node of a
/// static's placement, the loader writing the flag down its subtree
/// (`0x1005FB32`). Returned at `0x1001B218` whatever the object's hit points.
pub const TARGET_SHADE_STATIC: u8 = 7;

/// `0x100611A4`–`0x100611D3`: **destroyed is 0**, above 11 → 11, above
/// 0 → 3, at 0 → the overlay is not drawn at all.
///
/// The default the original carries into the test is 6, the shape's own
/// ink, and it skips the repaint when the colour is still 6 — so an
/// undamaged section is left as the silhouette drew it. Destroyed is `0`
/// here and `0xF3` in the HTAL bars; the two displays do not agree and
/// this follows each.
fn overlay_colour(section: &SectionState) -> Option<u8> {
    if section.destroyed {
        return Some(0);
    }
    match section_level(section) {
        level if level > 11 => Some(BAR_HIGH),
        level if level > 0 => Some(BAR_LOW),
        _ => None,
    }
}

/// `0x10061260`: `H T A L` and the eight sections' armour bars.
///
/// **Every bar is on one scale**: the layout takes each section's front
/// and rear armour as built (`0x10060EF2`) and the largest of the eight
/// fronts as the divisor (`0x10060F2C`), so a bar's height is that
/// section's armour against the whole Mech's heaviest section rather than
/// against its own. Eight equal columns, which is what this client drew,
/// is the one thing the display is not.
///
/// **The three torsos carry two bars.** Their width is halved
/// (`0x1006138F`, for indices 1 to 3) and the rear armour is drawn beside
/// the front one from the same base (`0x10061495`); nothing else has a
/// rear.
///
/// **The armour it still has is green and what it has lost is the damage
/// colour above it**: `0x10061424` draws `armour` rows in 15 from the
/// base, then `0x10061459` draws the remainder up to the section's full
/// height in 11 when the armour is at or under a quarter of what it was
/// built with, 3 above that, and `0xF3` for a destroyed section.
fn damage_bars(pen: &mut Pen<'_>, rect: Rect, sections: &[SectionState; SECTIONS]) {
    // `0x1009FCC0`: the four labels' own 16.16 pairs of the element,
    // through `0x1004AA30`; the colour byte is 6 for them (`0x10061266`).
    const LABELS: [(&str, i64); 4] = [("H", 0x1e1e), ("T", 0x5050), ("A", 0x9697), ("L", 0xd2d3)];
    const LABEL_Y: i64 = 0x199a;
    let label_y = rect.y + ((i64::from(rect.height) * LABEL_Y) >> 16) as i32;
    for (label, fraction) in LABELS {
        let x = rect.x + ((i64::from(rect.width) * fraction) >> 16) as i32;
        pen.text_at(x, label_y, label, REVERSE_TEXT);
    }
    // `0x10060D7E`: the eight bars' x fractions in the dispatcher's order
    // — head, left/centre/right torso, left/right arm, left/right leg —
    // all at `0x5555` down, `0x1414` of the width and `0x8000` of the
    // height (`0x10060EA6`).
    const BAR_X: [i64; SECTIONS] = [
        0x2323, 0x7373, 0x5a5a, 0x4141, 0xaaab, 0x9192, 0xe1e2, 0xc8c9,
    ];
    const BAR_Y: i64 = 0x5555;
    const BAR_WIDTH: i64 = 0x1414;
    const BAR_HEIGHT: i64 = 0x8000;
    let base = rect.y + ((i64::from(rect.height) * BAR_Y) >> 16) as i32;
    let height = ((i64::from(rect.height) * BAR_HEIGHT) >> 16) as i32;
    let width = ((i64::from(rect.width) * BAR_WIDTH) >> 16).max(1) as i32;
    let scale = sections.iter().fold(0.0f32, |a, s| a.max(s.front_built));
    if scale <= 0.0 || height <= 0 {
        return;
    }
    let pixels = |points: f32| ((points.max(0.0) / scale) * height as f32) as i32;
    for (index, section) in sections.iter().enumerate() {
        let x = rect.x + ((i64::from(rect.width) * BAR_X[index]) >> 16) as i32;
        let torso = (1..4).contains(&index);
        let bar = if torso { (width / 2).max(1) } else { width };
        armour_bar(
            pen,
            (x, base, bar),
            (pixels(section.front_armour), pixels(section.front_built)),
            (section.front_armour, section.front_built),
            section.destroyed,
        );
        if torso {
            armour_bar(
                pen,
                (x + bar, base, bar),
                (pixels(section.rear_armour), pixels(section.rear_built)),
                (section.rear_armour, section.rear_built),
                section.destroyed,
            );
        }
    }
}

/// One bar of `0x10061424`–`0x10061492`: what the section still has in 15
/// from the base down, and what it has lost above that in the damage
/// colour. Both are the standing bar `0x10029E41`, which grows upward from
/// the row it is given, so the pair hangs downward from `base`.
fn armour_bar(
    pen: &mut Pen<'_>,
    (x, base, width): (i32, i32, i32),
    (now, full): (i32, i32),
    (points, built): (f32, f32),
    destroyed: bool,
) {
    let (now, colour) = if destroyed {
        (0, DESTROYED)
    } else if points > built / 4.0 {
        (now, BAR_LOW)
    } else {
        (now, BAR_HIGH)
    };
    if now > 0 {
        pen.column_up(x, base + now, width, now, BAND);
    }
    if now < full {
        pen.column_up(x, base + full, width, full - now, colour);
    }
}

/// `0x1006606E`: the target pane — blank with an outline for none, a
/// sprite for a navigation marker, the target's wireframe where its damage
/// is known, the placeholder otherwise.
///
/// **The family is the first question**, as it is in the original: the
/// switch at `0x1006617A` sorts none-or-invalid, marker, actor and static
/// before anything is drawn, and only the last two reach a render.
fn target_pane(pen: &mut Pen<'_>, art: &HudArt, rect: Rect, state: &HudState) {
    // **On an accelerated device the pane is the target rendered**
    // (`0x100664D6`–`0x100666D9`: the pane filled black, the target's
    // object alone through the viewport render from a camera three
    // chassis extents away along the bearing) and the two-dimensional pass
    // outlines it in 8 (`0x100666DB`); the wireframe below is the software
    // path. The client renders the picture before the HUD draws.
    match &state.target {
        None => {
            pen.fill(rect, 0);
            pen.outline(rect, OUTLINE_EMPTY);
        }
        // **A navigation marker is a sprite, not an object** (`0x100661D7`).
        // The marker arm never reaches the render below: it puts one of two
        // shapes at the pane's own centre — `VTGT_NP` while the marker is
        // unreached and `VTGT_NR` once its `0x20` bit is set (`0x10066249`)
        // — and outlines the pane in 8. This client drew `NULLOBJ` there,
        // which is the placeholder for an object whose damage is unknown and
        // reads *Null Object!* on the frame.
        Some(target) if target.kind == TargetKind::NavPoint => {
            // **The black fill first**, `0x1006626F`: the arm clears the pane
            // with `0x1007E639` before the sprite and outlines it after,
            // which is the same pair the no-target arm above runs
            // (`0x100661A1`). Without it the world behind the pane shows
            // through around the icon.
            pen.fill(rect, 0);
            if let Some(shape) = art.shape(navpoint_pane_shape(target.identified)) {
                pen.blit(shape, rect.x + rect.width / 2, rect.y + rect.height / 2);
            }
            pen.outline(rect, OUTLINE_EMPTY);
        }
        Some(target) => {
            if state.target_pane_rendered {
                pen.outline(rect, OUTLINE_EMPTY);
                return;
            }
            match &target.sections {
                Some(sections) => wireframe(pen, art, rect, sections),
                None => {
                    if let Some(shape) = art.shape(NULLOBJ) {
                        pen.blit_corner(
                            shape,
                            rect.x + (rect.width - shape.width()) / 2,
                            rect.y + (rect.height - shape.height()) / 2,
                        );
                    }
                }
            }
        }
    }
}

/// The gauge's size inside its element (`0x10028F68` and `0x10029037`,
/// both storing `0x1E7A` and `0x8DC9` before `0x1004AA30` turns them into
/// pixels): **a twelfth of the element's width and 55% of its height**.
/// Both gauges are therefore tall and narrow — the pair of red columns
/// down the frame's two edges — and not the wide flat boxes this client
/// drew before the owner's 2026-09-06 flight.
const GAUGE_WIDTH: i64 = 0x1e7a;
const GAUGE_HEIGHT: i64 = 0x8dc9;

/// **How many ticks the speed needle takes to halve its gap**: the original
/// halves it once a draw (`0x100256B5`, its shift of 1 at `0x10090670`), and
/// its draws came about **2.5 ticks apart** (the owner's four reference
/// captures, 2.28 to 2.73 ticks a frame in `[0x100A6644]`). This client
/// draws at its own rate, 60 to 240 a second against the simulation's 182
/// ticks, so the halving is held to the original's time, not to a draw: the
/// needle closes `1 − 0.5^(ticks / 2.5)` of its gap however many draws those
/// ticks are spread over, and at one draw every 2.5 ticks it draws the
/// original's rows draw for draw. On a gauge 102 rows high (1920x1080)
/// from closed to full it reaches the top row in 17 ticks, 93 ms (six frames
/// at 60 Hz, 100 ms), where the original's arithmetic takes 7 draws, 17.5
/// ticks, 96 ms; from full to half in 15 ticks, 82 ms (the original's 6
/// draws, 82 ms). The drive ramp it read before took about 1.2 s.
pub const NEEDLE_HALF_GAP_TICKS: f32 = 2.5;

/// **The speed needle's ease** (`0x100256B5` over the state at
/// `0x10090668`: current, target, shift): kept by the HUD's caller from one
/// draw to the next, as the original keeps it in one global.
///
/// [`Self::advance`] moves the needle toward its lever by the ticks since
/// the last call ([`NEEDLE_HALF_GAP_TICKS`]); a second call on the same
/// tick leaves it where it was, so a HUD built twice in a frame (the
/// cockpit's and the screen's) eases once.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct NeedleEase {
    eased: f32,
    rising: bool,
    tick: i32,
}

impl NeedleEase {
    /// The needle at `tick` for `lever`'s target: the gap closed by half for
    /// every [`NEEDLE_HALF_GAP_TICKS`] since the last call, never past the
    /// target. A tick earlier than the last (another mission) restarts the
    /// clock there with the needle where it stood.
    #[must_use]
    pub fn advance(&mut self, lever: SpeedNeedle, tick: i32) -> SpeedNeedle {
        let ticks = tick.saturating_sub(self.tick).max(0);
        self.tick = tick;
        let target = lever.target();
        let gap = target - self.eased;
        if ticks > 0 && gap != 0.0 {
            let closed = 1.0 - 0.5f32.powf(ticks as f32 / NEEDLE_HALF_GAP_TICKS);
            let next = self.eased + gap * closed;
            self.eased = if gap > 0.0 {
                next.min(target)
            } else {
                next.max(target)
            };
            self.rising = gap > 0.0;
        }
        SpeedNeedle {
            eased: self.eased,
            rising: self.rising,
            ..lever
        }
    }
}

/// **The needle's eased length in whole rows**, signed (`0x10029B8A`–
/// `0x10029BE2`): the gauge's height times the pilot's lever, truncated,
/// and in reverse halved toward zero and negated; then eased in 16.16 and
/// shifted back, a floor.
///
/// The original's ease rounds its step down, so a needle rising to a
/// length stops a 65536th short and draws one row less, and one falling to
/// it lands exactly; the ease here is carried in shares of the height, so
/// the original's whole-row target bounds it from the side it comes from.
fn needle_rows(needle: SpeedNeedle, gauge_h: i32) -> i32 {
    let full = (gauge_h as f32 * needle.lever.clamp(0.0, 1.0)) as i32;
    let target = if needle.reverse { -(full / 2) } else { full };
    let eased = (gauge_h as f32 * needle.eased).floor() as i32;
    if needle.rising {
        eased.min(target - 1)
    } else {
        eased.max(target)
    }
}

/// **The speed gauge's needle is the pilot's lever** (`0x10029B8A`–
/// `0x10029C90`): the gauge's height times the command block's throttle
/// axis `[[mech+0x4C]+8]` (the player's `0x100A7AF0`, which the throttle
/// keys write) over its full scale `1/64` (`0x1008731C`), eased; neither
/// the speed nor the drive ramp is in it. Returns the needle's base below
/// the zero row and the height handed to [`Pen::column_up`], which draws
/// nothing at a height under one (`0x10029E41`).
///
/// The branch is the reverse byte's, not the length's sign
/// (`0x10029C18`): in reverse the eased rows are negated back and capped at
/// half the height, and the base moves down by them; forward they are
/// capped at the height less one; then **one longer** either way
/// (`0x10029C72`). So a full throttle fills the box from its zero to the
/// row under its top line, a full reverse from the row over the zero to
/// the row over its floor, and a needle easing across the zero after the
/// reverse key draws nothing until it crosses.
///
/// Until round fifteen it read the drive ramp (the lever times the legs'
/// impairment, a second and more to fill), and until round fourteen the
/// speed over a stand-in full scale of 200 kph.
fn speed_needle(needle: SpeedNeedle, gauge_h: i32) -> (i32, i32) {
    let rows = needle_rows(needle, gauge_h);
    if needle.reverse {
        let length = (-rows).min(gauge_h / 2);
        (length, length + 1)
    } else {
        (0, rows.min(gauge_h - 1) + 1)
    }
}

/// `0x100696CB` and `0x10029A91`: `Speed:` then `%d kph`, and the gauge's
/// box and needle.
///
/// **The gauge stands on the element's right edge** (`0x10028F9F`): its
/// box runs from `width − gauge_width − 1` to `width − 1` across and from
/// `height − (gauge_height + gauge_height/2) − 3` to `height − 1` down, all
/// relative to the element's own rectangle, outlined in colour 10. Its
/// zero is not the box's floor but `height − gauge_height/2 − 2`
/// (`0x10029015`), a third of the way up: **forward fills upward from
/// there in 15 and reverse downward in 7**, by the pilot's lever
/// ([`speed_needle`]), which is why a standing Mech shows a tick low in
/// the box rather than an empty one.
fn speed_pane(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let colour = if state.reverse {
        REVERSE_TEXT
    } else {
        TEXT_DEFAULT
    };
    let (x, y) = text_origin(22, rect);
    let line = pen.line_height();
    pen.text_at(x, y, "Speed:", colour);
    pen.text_at(x, y + line, &format!("{} kph", state.speed_kph), colour);
    let gauge_w = ((rect.width as i64 * GAUGE_WIDTH) >> 16) as i32;
    let gauge_h = ((rect.height as i64 * GAUGE_HEIGHT) >> 16) as i32;
    if gauge_w < 2 || gauge_h < 2 {
        return;
    }
    let left = rect.x + rect.width - gauge_w - 1;
    let right = rect.x + rect.width - 1;
    let top = rect.y + rect.height - (gauge_h + gauge_h / 2) - 3;
    let bottom = rect.y + rect.height - 1;
    pen.line((left, top), (left, bottom), 10);
    pen.line((right, top), (right, bottom), 10);
    pen.line((left, top), (right, top), 10);
    pen.line((left, bottom), (right, bottom), 10);
    // The needle, `0x10029B8A`–`0x10029C90`: the lever's share of the
    // gauge's height, eased; in 7 in reverse, by the reverse byte.
    let zero_y = rect.y + rect.height - gauge_h / 2 - 2;
    let needle = state.speed_needle;
    let (below, length) = speed_needle(needle, gauge_h);
    let colour = if needle.reverse { BAR_EMPTY } else { BAND };
    if length > 0 {
        pen.column_up(left + 1, zero_y + below, gauge_w - 1, length, colour);
    }
}

/// `0x10069C8A` and `0x10029C9C`: `Alt:` then `%.2f m`, and the jets' box
/// filled by their fuel.
///
/// **The mirror of the speed gauge, on the element's left edge**
/// (`0x10029037`): the box from `0` to `gauge_width` across and from
/// `height − (gauge_height + gauge_height/2) − 3` to `height − 1` down,
/// outlined in 10, with the fuel filling **upward from the box's floor**
/// in colour 11 — the whole inside of the box is the tank, unlike the
/// speed gauge's offset zero.
fn altitude_pane(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let (x, y) = text_origin(26, rect);
    let line = pen.line_height();
    pen.text_at(x, y, "Alt:", TEXT_DEFAULT);
    pen.text_at(
        x,
        y + line,
        &format!("{:.2} m", state.altitude_m),
        TEXT_DEFAULT,
    );
    let Some(fuel) = state.jump_fuel else {
        return;
    };
    pen.text_at(x, y + 2 * line, "Jets", TEXT_DEFAULT);
    let gauge_w = ((rect.width as i64 * GAUGE_WIDTH) >> 16) as i32;
    let gauge_h = ((rect.height as i64 * GAUGE_HEIGHT) >> 16) as i32;
    if gauge_w < 2 || gauge_h < 2 {
        return;
    }
    let left = rect.x;
    let right = rect.x + gauge_w;
    let top = rect.y + rect.height - (gauge_h + gauge_h / 2) - 3;
    let bottom = rect.y + rect.height - 1;
    pen.line((left, top), (left, bottom), 10);
    pen.line((right, top), (right, bottom), 10);
    pen.line((left, top), (right, top), 10);
    pen.line((left, bottom), (right, bottom), 10);
    // `0x10029115`: the tank is the box's inside, and the column's base
    // is the row above its floor.
    let inner = (bottom - top - 2).max(1);
    let filled = (((inner + 1) as f32) * fuel.clamp(0.0, 1.0)).round() as i32;
    pen.column_up(
        left + 1,
        bottom - 1,
        gauge_w - 1,
        filled.clamp(0, inner),
        BAR_HIGH,
    );
}

/// The heat readouts' label and its colour (`0x100699AF`–`0x10069A26`).
///
/// **`Heat` is drawn in 14, the ordinary text colour**, and only a Mech
/// that has shut down takes 11: the original tests `[mech+0xE40] & 4` for
/// the shutdown and `& 8` for an override, writing `Shutdown...` or
/// `Overridden` in 11 and `Heat` in 14. This client drew all three in 11,
/// which is why the label read red when nothing was wrong. **The override
/// is not modelled**; `HudState` carries the shutdown alone.
/// `0x100699AF`: the heat readout's label — `Heat`, or `Shutdown...` and
/// `Overridden` by `+0xE40 & 4` and `& 8`, in colour 11.
///
/// **The first of those bits is the overheat latch**, taken the moment the
/// heat passes the threshold and six seconds before the Mech actually goes;
/// see [`crate::hud::HeatWarning`].
fn heat_label(state: &HudState) -> (&'static str, u8) {
    match state.heat_warning {
        crate::hud::HeatWarning::Imminent => ("Shutdown...", BAR_HIGH),
        crate::hud::HeatWarning::Overridden => ("Overridden", BAR_HIGH),
        crate::hud::HeatWarning::None => ("Heat", TEXT_DEFAULT),
    }
}

/// `0x1006994C` and `0x10029747`: the label and the three-segment bar.
fn heat_bar(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let (label, colour) = heat_label(state);
    let (x, y) = text_origin(24, rect);
    pen.text_at(x, y, label, colour);
    // `0x10028DF0`: the bar at half the height, `0x2DB7` tall.
    let bar_y = rect.y + rect.height / 2;
    let bar_h = (((rect.height as i64) * 0x2db7) >> 16).max(2) as i32;
    let width = rect.width;
    let reading = ((state.heat.clamp(0.0, 100.0) / 100.0) * width as f32) as i32;
    if reading >= width {
        pen.bar(rect.x, bar_y, width, bar_h, BAR_HIGH);
    } else if reading <= 0 {
        pen.bar(rect.x, bar_y, width, bar_h, BAR_EMPTY);
    } else {
        let (inner, outer) = if reading < width / 2 {
            (reading, BAR_EMPTY)
        } else {
            (width - reading, BAR_HIGH)
        };
        let middle = width - 2 * inner;
        pen.bar(rect.x, bar_y, inner, bar_h, BAR_LOW);
        pen.bar(rect.x + inner + 1, bar_y, middle, bar_h, outer);
        pen.bar(rect.x + inner + 1 + middle, bar_y, inner, bar_h, BAR_LOW);
    }
}

/// `0x10029521`: ticks every 15° from −90° to the heat's angle.
fn heat_dial(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let (label, colour) = heat_label(state);
    let (x, y) = text_origin(32, rect);
    pen.text_at(x, y, label, colour);
    let centre = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let radius = (rect.width.min(rect.height) / 2 - 2).max(2) as f32;
    let angle_end = (state.heat.clamp(0.0, 100.0) * 3.6) as i32 - 90;
    let mut angle = -90;
    while angle <= angle_end {
        let colour = if angle >= 270 {
            10
        } else if angle > 120 {
            3
        } else {
            14
        };
        let radians = (angle as f32).to_radians();
        let (dx, dy) = (radians.cos(), radians.sin());
        let from = (
            centre.0 + (dx * radius * 0.7) as i32,
            centre.1 + (dy * radius * 0.7) as i32,
        );
        let to = (
            centre.0 + (dx * radius) as i32,
            centre.1 + (dy * radius) as i32,
        );
        pen.line(from, to, colour);
        angle += 15;
    }
}

/// `0x10069BCE` and `0x100298FB`: `dH/dT` as a bar of the rate.
fn heat_rate(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let (x, y) = text_origin(33, rect);
    pen.text_at(x, y, "dH/dT", TEXT_DEFAULT);
    let rate = (state.heat_rate * 1024.0) as i32;
    let (fill, rest, value) = if rate < 1 {
        (BAR_EMPTY, BAR_EMPTY, 0)
    } else if rate < 0x300 {
        (BAR_LOW, BAR_EMPTY, rate)
    } else {
        (BAR_HIGH, BAR_LOW, rate - 0x300)
    };
    let bar_y = rect.y + rect.height / 2;
    let bar_h = (((rect.height as i64) * 0x2db7) >> 16).max(2) as i32;
    let filled =
        ((rect.width as i64 * i64::from(value)) / 0x300).clamp(0, i64::from(rect.width)) as i32;
    if filled > 0 {
        pen.bar(rect.x, bar_y, filled, bar_h, fill);
    }
    if filled < rect.width {
        pen.bar(rect.x + filled, bar_y, rect.width - filled, bar_h, rest);
    }
}

/// `0x10065990`: the target's name in its relation's colour, and its range.
fn target_readout(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let Some(target) = &state.target else {
        return;
    };
    let colour = readout_colour(target.kind, target.relation, target.identified);
    let name = name_str(&target.name);
    let name = if name.is_empty() {
        match target.kind {
            TargetKind::Actor => "Mech",
            TargetKind::Static => "Installation",
            TargetKind::NavPoint => "Nav Point",
        }
    } else {
        name
    };
    pen.text_at(rect.x, rect.y, name, colour);
    let metres = (target.distance_units / 100.0) as i32;
    let range = if metres > 1000 {
        format!("{:.2}k", metres as f32 / 1000.0)
    } else {
        format!("{metres}m")
    };
    let width = pen.font.text_width(&range);
    pen.text_at(
        rect.x + rect.width - width,
        rect.y + pen.line_height(),
        &range,
        TEXT_DEFAULT,
    );
}

/// `0x10042EBF` and its layout `0x10042BD0`: the two message-bar lines.
///
/// **The layout is the sprite's own, not a table's.** The rectangle starts as
/// the whole frame, is scaled about its centre down to `MSGBAR`'s size
/// (`0x1004AE02` into `0x1004ACE5`), and is then moved so its left edge is at
/// `x = 0` and — by the sign the slot index picks (`0x10042C67`) — slot `0`'s
/// **top** is at the top of the frame and slot `1`'s **bottom** at the bottom
/// of it.
///
/// The text sits at `0x28F` of the bar's width in 16.16 — **one per cent**
/// in from the left (`0x1004AA30` with the pair the table ships) — and
/// vertically centred on the bar, `(height − glyph height) / 2`
/// (`0x10042D13`–`0x10042D42`).
///
/// A frame with no `MSGBAR` in it draws the text alone rather than nothing,
/// so a missing plate does not silently swallow the words.
fn message_bar(
    pen: &mut Pen<'_>,
    art: &HudArt,
    width: i32,
    height: i32,
    messages: &crate::hud::MessageLines,
) {
    let plate = art.shape(MSGBAR);
    // **The plate spans the frame**, and that is the one host choice here.
    // `0x1004AE02` makes the rectangle the sprite's own size, which on the
    // original's screen — always one of the three authored sizes — is the
    // full width. A window this project can open is any width at all, so the
    // rule that reproduces what the original shows is "the frame's width",
    // not "the art's width magnified": the latter leaves the plate ending
    // short of the edge on anything but an exact variant size.
    let bar_width = width;
    let bar_height = plate.map_or(pen.line_height(), |shape| {
        pen.magnify(shape.frame.height as i32).max(1)
    });
    let text_x = ((i64::from(bar_width) * i64::from(TEXT_INSET)) >> 16) as i32;
    let text_y = (bar_height - pen.line_height()) / 2;
    for slot in 0..crate::hud::MESSAGE_LINES {
        let Some(line) = messages.line(slot) else {
            continue;
        };
        let top = if slot == 0 { 0 } else { height - bar_height };
        if let Some(shape) = plate {
            pen.blit_stretched(shape, 0, top, bar_width, bar_height);
        }
        pen.text_at(text_x, top + text_y, name_str(line), TEXT_DEFAULT);
    }
}

/// Where the message bar's text starts across the bar, in 16.16: `0x28F`,
/// which the slot table ships at `+0x04` for both slots and `0x1004AA30`
/// multiplies by the bar's width. One per cent.
const TEXT_INSET: i32 = 0x28F;

/// The panel the Command Computer is drawn on: the palette's own dark ground,
/// the same index the empty half of a bar readout uses.
const PANEL_FILL: u8 = 0;

/// **The Command Computer**, `b`.
///
/// The labels, their order and the footer are the module's own; the layout is
/// this project's, because the menu engine that positions the original's
/// panels is not recovered — only the tree it walks. It is drawn centred and
/// over everything, like the message bar, since it is a panel rather than a
/// HUD element and the player reads it while the world carries on.
///
/// Each row is picked by its number, which is the one departure from the
/// original's interface: it drives the same six orders through the same
/// per-point state, and the `ALT` shortcuts still reach them directly.
fn command_computer(
    pen: &mut Pen<'_>,
    width: i32,
    height: i32,
    menu: &crate::hud::CommandComputer,
) {
    let line = pen.line_height();
    let half = line / 2;
    let rows = menu.rows.iter().flatten().count() as i32;
    // Title, a gap, the rows, a gap, the footer.
    let panel_height = line * (rows + 2) + half * (rows + 3);
    let panel_width = (width / 2).max(line * 12);
    let x = (width - panel_width) / 2;
    let y = (height - panel_height) / 2;

    pen.fill(
        Rect {
            x,
            y,
            width: panel_width,
            height: panel_height,
        },
        PANEL_FILL,
    );
    let inset = half.max(2);
    let mut row_y = y + half;
    pen.text_at(x + inset, row_y, menu.title, REVERSE_TEXT);
    row_y += line + half;
    for (index, row) in menu
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| Some((index, row.as_ref()?)))
    {
        // **The pad's choice, in reverse**: the row filled in the text's
        // colour and written in the panel's. This project's, for a player
        // who steps the rows rather than numbering them.
        let chosen = menu.highlighted == Some(index);
        if chosen {
            pen.fill(
                Rect {
                    x: x + inset / 2,
                    y: row_y - half / 2,
                    width: panel_width - inset,
                    height: line + half,
                },
                TEXT_DEFAULT,
            );
        }
        let colour = if chosen {
            PANEL_FILL
        } else if row.available {
            TEXT_DEFAULT
        } else {
            BAR_EMPTY
        };
        let label = if row.key == 0 {
            pen.text_at(x + inset, row_y, row.label, colour)
        } else {
            let mut label = *b"0. ";
            label[0] = b'0' + row.key;
            let width = pen.text_at(
                x + inset,
                row_y,
                std::str::from_utf8(&label).unwrap_or("? "),
                colour,
            );
            width + pen.text_at(x + inset + width, row_y, row.label, colour)
        };
        if !row.detail.is_empty() {
            let detail_x = x + inset + label.max(panel_width / 2);
            pen.text_at(detail_x, row_y, row.detail, colour);
        }
        row_y += line + half;
    }
    pen.text_at(x + inset, row_y + half, menu.footer, BAR_EMPTY);
}

/// `0x10068A01`: the objectives pane's lines.
fn objectives_pane(pen: &mut Pen<'_>, rect: Rect, objectives: &crate::hud::ObjectiveText) {
    let line = pen.line_height();
    let half = line / 2;
    let mut y = rect.y;
    pen.text_at(rect.x, y, "MISSION OBJECTIVES", REVERSE_TEXT);
    y += line + half;
    for text in objectives.lines.iter().take(usize::from(objectives.count)) {
        for row in objective_rows(name_str(text), rect.width, |text| pen.text_width(text)) {
            pen.text_at(rect.x, y, row, TEXT_DEFAULT);
            y += line + half;
        }
    }
}

/// Wrap authored descriptions using the actual font advances, retaining every
/// word and breaking an oversized token only at a character boundary.
fn objective_rows(text: &str, width: i32, measure: impl Fn(&str) -> i32) -> Vec<&str> {
    let mut remaining = text.trim();
    let mut rows = Vec::new();
    while !remaining.is_empty() {
        let mut end = 0;
        for (at, character) in remaining.char_indices() {
            let next = at + character.len_utf8();
            if measure(&remaining[..next]) > width {
                break;
            }
            end = next;
        }
        if end == remaining.len() {
            rows.push(remaining);
            break;
        }
        if end == 0 {
            end = remaining.chars().next().unwrap().len_utf8();
        }
        let split = remaining[..end]
            .rfind(' ')
            .filter(|at| *at > 0)
            .unwrap_or(end);
        rows.push(remaining[..split].trim_end());
        remaining = remaining[split..].trim_start();
    }
    rows
}

/// `0x10033CB7` and `0x10033A56`: the strip, the twist band and the
/// markers, **inside element 28's rectangle and clipped by it**.
///
/// The rectangle is the surface the original draws them into — the
/// element's own `+0xA4`, which the set-up `0x100330E8` takes and every
/// blit here is given — and the coordinates are relative to it: the
/// strip's centre at `0.5` of its width and its baseline at `0.4` of
/// its height, the pair at `0x10099EE8` put through `0x1004AA30` as
/// 16.16 fractions of the rectangle's size. The `COMPASS` art is a full
/// 360 degrees of strip at `width / 360` pixels a degree
/// (`[0x100AD31C]`, `0x10033173`), which on a 960-pixel frame is over
/// three times the rectangle wide, so **the rectangle is the window**;
/// without the clip the strip covered the whole frame, which is what
/// this client drew before.
/// Where the compass strip's two copies land, and how wide the strip is
/// **drawn**.
///
/// **The whole of this is in frame pixels, and that is the point.** The
/// original authors its HUD art at three sizes and runs at one of them, so
/// its art pixels *are* its screen pixels and `0x10033CB7` can use the
/// shape's own width for both the degrees-per-pixel and the wrap without
/// distinguishing them. This client runs at an arbitrary window size and
/// magnifies the nearest authored set by [`art_scale`], so the two are not
/// the same number and using the art's raises two faults at once — see the
/// test below, which is what caught them.
///
/// - `[0x100AD31C]` is `strip width / 360`, set at `0x10033173` from the
///   shape's own width, so a degree is a *drawn* pixel: the strip has to
///   travel its whole drawn length over a full turn or the heading under the
///   marker is not the Mech's.
/// - The wrap at `0x10033D11`/`0x10033D2C` is `ftol(per_degree × 360)` —
///   which is that same drawn width, not the art's. Wrapping by the art's
///   leaves the two copies **overlapping** by the difference, and where the
///   window falls inside that overlap the strip is drawn twice at two
///   different phases: every label appears twice, interleaved. At 960×600 the
///   art is the 640×480 set at a scale of 1.25, so a 716-pixel strip is drawn
///   895 wide and the copies overlapped by 179 of the window's 272.
/// - The side the second copy goes on is decided by `x >= 0` at `0x10033D0B`,
///   and **that zero is the element surface's own left edge** — every blit in
///   this routine is given the element's surface at `+0xA4`, so the
///   original's coordinates are relative to it. Against the frame's origin
///   instead, the test picks the wrong side wherever the window does not
///   start at zero.
fn compass_strip(rect: Rect, art_width: i32, scale: f32, bearing_degrees: f32) -> (i32, i32, i32) {
    let drawn = (art_width as f32 * scale).round() as i32;
    let centre_x = rect.x + ((rect.width as i64 * 0x8000) >> 16) as i32;
    let per_degree = drawn as f32 / 360.0;
    let bearing = bearing_degrees.rem_euclid(360.0);
    let x = centre_x - (per_degree * bearing).round() as i32;
    // `0x10033D0B`: the wrapped copy a whole strip away, on the side the
    // first one left uncovered — surface-relative, so against `rect.x`.
    let other = if x < rect.x { x + drawn } else { x - drawn };
    (x, other, drawn)
}

/// **The torso's compass bearing**, degrees rising clockwise as the strip's
/// labels do, from the legs' heading and the torso's twist, which rise to
/// the pilot's left: their sum's negative. See [`compass`].
fn compass_bearing(heading_degrees: f32, twist_degrees: f32) -> f32 {
    -(heading_degrees + twist_degrees)
}

fn compass(pen: &mut Pen<'_>, art: &HudArt, rect: Rect, state: &HudState) {
    let Some(strip) = art.shape(COMPASS) else {
        return;
    };
    let centre_x = rect.x + ((rect.width as i64 * 0x8000) >> 16) as i32;
    let base_y = rect.y + ((rect.height as i64 * 0x6666) >> 16) as i32;
    // `0x10033D45`: the marker's ink above and below the baseline, which
    // the band's height and the pitch arrows' offsets are measured from
    // (`[0x100AD320]` and `[0x100AD328]`).
    let (ascent, descent) = art.shape(CMPMKR3).map_or((2, 2), |marker| {
        let top = marker.frame.top;
        ((-top).max(1), (marker.height() + top).max(1))
    });
    // **The strip follows the torso, and the band points at the legs** (the
    // owner, who plays the original, 2026-09-25). The overlay pass reads the
    // other way round in the binary: `0x100176CB` hands `0x10033CB7` the
    // actor's `+0x60` yaw for the strip and the pan ramp `mech+0x0C` for the
    // band, and this project had taken `+0x60` for the legs. His flight says
    // the scale turns with the torso, so either `+0x60` is the torso's yaw
    // or the reading is short a step; `docs/behavior/hud.md`, *The compass*,
    // records it as open. So the strip is placed from the torso's facing,
    // and everything the original keyed on the twist is keyed on where the
    // legs lie from it, in the same frame.
    //
    // **The strip is a bearing, and this client's headings are not**
    // (the owner, 2026-09-28: facing north, the torso turned 90 degrees
    // left read east). The strip's labels rise to the right, N, 03, 06, E,
    // and this client's heading rises to the pilot's left (`+X`, see
    // `mercs_render::math`), so the bearing is the heading's negative, and
    // on that strip the legs lie the twist's own way from the torso.
    let bearing = compass_bearing(state.heading_degrees, state.torso_twist_degrees);
    let (x, other, drawn) = compass_strip(rect, strip.width(), pen.scale, bearing);
    let per_degree = drawn as f32 / 360.0;
    pen.clip = Some(rect);
    pen.blit_corner(strip, x, base_y);
    pen.blit_corner(strip, other, base_y);
    // **The twist band** (`0x10033D75`): from the centre, `ftol(twist)`
    // pixels wide — the original passes the angle itself as the width,
    // not the angle in the strip's pixels a degree — and the marker's
    // ascent tall, ending on the baseline, in colour 15.
    let twist = state.torso_twist_degrees;
    let band = twist.round() as i32;
    if band != 0 {
        let (from, width) = if band < 0 {
            (centre_x + band, -band)
        } else {
            (centre_x, band)
        };
        pen.fill(Rect::new(from, base_y - ascent, width, ascent), BAND);
    }
    if let Some(marker) = art.shape(CMPMKR3) {
        pen.blit(marker, centre_x, base_y);
    }
    // **The markers** (`0x10033A56`): the pitch arrows against the
    // strip's ink, the twist marker at the twist in the strip's pixels a
    // degree — which is the angle scaled, unlike the band above.
    if state.pitch_degrees > 3.0 {
        if let Some(arrow) = art.shape(CRTUP) {
            pen.blit_corner(arrow, centre_x, base_y - ascent - arrow.height());
        }
    } else if state.pitch_degrees < -3.0
        && let Some(arrow) = art.shape(CRTDOWN)
    {
        pen.blit_corner(arrow, centre_x, base_y + descent);
    }
    if twist == 0.0 {
        if let Some(marker) = art.shape(CMPMKR2) {
            pen.blit(marker, centre_x, base_y);
        }
    } else if let Some(marker) = art.shape(CMPMKR1) {
        pen.blit(
            marker,
            centre_x + (per_degree * twist).round() as i32,
            base_y,
        );
    }
    if let Some(marker) = art.shape(CMPMKR4) {
        pen.blit(marker, centre_x, base_y);
    }
    if twist > 3.0 {
        if let Some(arrow) = art.shape(CRTRGHT) {
            pen.blit_corner(arrow, rect.x + rect.width - arrow.width(), base_y);
            if twist > 90.0 {
                pen.blit_corner(arrow, rect.x + rect.width - 2 * arrow.width(), base_y);
            }
        }
    } else if twist < -3.0
        && let Some(arrow) = art.shape(CRTLFT)
    {
        pen.blit_corner(arrow, rect.x, base_y);
        if twist < -90.0 {
            pen.blit_corner(arrow, rect.x + arrow.width(), base_y);
        }
    }
    pen.clip = None;
}

/// `0x100333E1`: the reticle's shape by the selected weapon's state, at
/// the aim's projection.
fn reticle(pen: &mut Pen<'_>, art: &HudArt, state: &HudState) {
    let Some((x, y)) = state.reticle else {
        return;
    };
    let id = match state.reticle_kind {
        ReticleKind::Inoperative => RCLINOP,
        ReticleKind::Plain => RETICLE,
        ReticleKind::Target => RCLTGT,
        ReticleKind::MissilePlain | ReticleKind::NoLock => RCLNOLK,
        ReticleKind::MissileLock => RCLLOCK,
        ReticleKind::GroupLock => RCLGLOC,
        ReticleKind::PartialLock => RCLPLOC,
    };
    if let Some(shape) = art.shape(id) {
        pen.blit(shape, x, y);
    }
}

/// **The lock-on flourish**: three spinning rectangles closing onto a new
/// target. See [`crate::hud::LockOn`], which carries the recovery and the one
/// thing to know about it — the module computes this every frame and its draw,
/// `0x10033779`, is an empty function, so the geometry is recovered and the
/// pixels are this project's.
///
/// Each rectangle is drawn as four lines about its centre, turned by its own
/// angle. The colour is the target's relation, so the flourish arrives in the
/// same ink as the corners it closes onto.
fn lock_on_flourish(pen: &mut Pen<'_>, state: &HudState) {
    let relation = state
        .target
        .as_ref()
        .map_or(Relation::Enemy, |target| target.relation);
    let colour = match relation {
        Relation::Friendly => LOCK_ON_FRIENDLY,
        Relation::Enemy => LOCK_ON_ENEMY,
        Relation::Neutral => LOCK_ON_NEUTRAL,
    };
    for ring in state.lock_on.rings.iter().flatten() {
        if ring.half.0 <= 0 || ring.half.1 <= 0 {
            continue;
        }
        let (sin, cos) = ring.angle.to_radians().sin_cos();
        // The four corners of the rectangle, turned about its centre. Written
        // out rather than looped because the turn is the only interesting part
        // and a loop would hide it.
        let corner = |dx: f32, dy: f32| -> (i32, i32) {
            (
                ring.centre.0 + (dx * cos - dy * sin) as i32,
                ring.centre.1 + (dx * sin + dy * cos) as i32,
            )
        };
        let (w, h) = (ring.half.0 as f32, ring.half.1 as f32);
        let points = [corner(-w, -h), corner(w, -h), corner(w, h), corner(-w, h)];
        for edge in 0..4 {
            pen.line(points[edge], points[(edge + 1) % 4], colour);
        }
    }
}

/// The flourish's ink, by relation: the same three the target corners use.
const LOCK_ON_FRIENDLY: u8 = 1;
const LOCK_ON_ENEMY: u8 = 11;
const LOCK_ON_NEUTRAL: u8 = 7;

/// `0x10033E92` and `0x100340EF`: the four corners round an on-screen
/// target, the edge marker for one off screen, the nav-point shape.
fn target_box(pen: &mut Pen<'_>, art: &HudArt, space: Space, state: &HudState) {
    let Some(target) = &state.target else {
        return;
    };
    let Some(screen) = target.screen else {
        return;
    };
    let relation = match target.relation {
        Relation::Friendly => 0,
        Relation::Enemy => 1,
        Relation::Neutral => 2,
    };
    match screen {
        TargetScreen::OffScreen { x, y } => {
            // **A marker off screen is `TGTOFFF`**, not its relation's
            // marker: the marker arm of the dispatch `0x100338D9` loads the
            // pair `0xC4`/`0xCA` at `0x10033994` — `TGTNP` on screen and
            // `TGTOFFF` off it — and never asks `0x1002A7C1` for a relation
            // at all. `TGTOFFP`, the fourth off-screen shape, is authored
            // and unread.
            let id = off_screen_shape(target.kind, target.relation);
            let x = x.clamp(0, space.width - 1);
            let y = y.clamp(0, space.height - 1);
            if let Some(shape) = art.shape(id) {
                pen.blit(shape, x, y);
            }
        }
        TargetScreen::OnScreen { x, y, half } => {
            if target.kind == TargetKind::NavPoint {
                if let Some(shape) = art.shape(TGTNP) {
                    pen.blit(shape, x, y);
                }
                return;
            }
            // **No floor** (wave 5, B8; the owner's Q16 of stage 3): both
            // builds blit the four corners at the point `±` the half-size as
            // computed (16-bit `0x1003402B`-`0x100340E3`, 8-bit
            // `0x10025BEE`-`0x10025C40`), so a far target's corners meet.
            // This drawing held them two pixels apart; the client's floor is
            // the HUD's (`target_anchor::Floor`).
            let half = half.max(0);
            let corners = TARGET_CORNERS[relation];
            let points = [
                (x - half, y - half),
                (x + half, y - half),
                (x - half, y + half),
                (x + half, y + half),
            ];
            for (id, (cx, cy)) in corners.iter().zip(points) {
                if let Some(shape) = art.shape(*id) {
                    pen.blit(shape, cx, cy);
                }
            }
        }
    }
}

/// The radar descriptors' default ranges (`+0x20` of `0x1009E588`,
/// `0x1009E630` and `0x1009E6D8`): 200,000 units across the pane for the two
/// radar modes, 100,000 for the map.
///
/// This is the range a mission opens on and the one every reading of the
/// plan was taken at. A client that offers the zoom keys should ask
/// [`RadarZoom`] for the live range instead, because they move it.
#[must_use]
pub fn radar_range(mode: u8) -> f32 {
    RadarZoom::new().range(mode)
}

/// One radar descriptor's zoom fields, read from the three descriptors.
///
/// The three are `0x1009E588` (mode 1), `0x1009E630` (mode 2) and
/// `0x1009E6D8` (the map), and the two radar descriptors are identical.
/// Everything here is a **32-bit integer** in the original, including the
/// halving, and it is kept as one: the range only becomes a float on its way
/// into the plan camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadarDescriptor {
    /// `+0x20`, the range a reset restores.
    pub default_range: i32,
    /// `+0x24`, the bound the zoom-in arm wraps below.
    pub min_range: i32,
    /// `+0x28`, the bound the zoom-out arm wraps above and the value the
    /// zoom-in arm wraps *to*.
    pub max_range: i32,
}

/// The two radar modes' descriptor: 200,000 across the pane, bounded by
/// 50,000 and 400,000.
pub const RADAR_DESCRIPTOR: RadarDescriptor = RadarDescriptor {
    default_range: 200_000,
    min_range: 50_000,
    max_range: 400_000,
};

/// The map's descriptor: 100,000 across the frame, bounded by 12,500 and
/// 100,000 — so the map's maximum **is** its default and it can only be
/// zoomed in.
pub const MAP_DESCRIPTOR: RadarDescriptor = RadarDescriptor {
    default_range: 100_000,
    min_range: 12_500,
    max_range: 100_000,
};

/// Which of the three descriptors a radar mode selects, or `None` with the
/// radar off — the original's null descriptor, on which the zoom returns
/// without doing anything.
#[must_use]
pub const fn radar_descriptor_index(mode: u8) -> Option<usize> {
    match mode {
        1 => Some(0),
        2 => Some(1),
        4 => Some(2),
        _ => None,
    }
}

/// The three descriptors' live ranges (`+0x18`) and the zoom that moves
/// them, `0x10050BE5(mode)`.
///
/// **Reset, in and out act on the current mode's descriptor alone**, so the
/// small radar, the large radar and the map each keep their own zoom. The
/// original selects it through `radar_descriptors[[0x101087A8]]`; this takes
/// the mode, which is the same choice made one step earlier.
///
/// **Both arms halve, and that is the code as read.** `0x10050C47` and
/// `0x10050C74` are the same `cdq; sub; sar 1`, so `RADAR_ZOOM_OUT` shrinks
/// the range exactly as `RADAR_ZOOM_IN` does; the two differ only in which
/// bound they wrap at, and a halving can never exceed `+0x28`, so **only the
/// in key ever wraps**. The zoom therefore cycles inward on either key —
/// 200,000, 100,000, 50,000, 400,000 on the in key — while the out key
/// halves forever, reaching zero on the eighteenth press. The original then
/// divides `+0x20` by the range at `0x10050CA3` to derive a magnification
/// into `+0x2C`, which on that press is an integer divide by zero.
///
/// None of that is corrected here. See `docs/behavior/hud.md`, *The radar's
/// zoom*, and the decision recorded in `docs/GOAL_HUD_KEYS.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadarZoom {
    ranges: [i32; 3],
}

impl Default for RadarZoom {
    fn default() -> Self {
        Self::new()
    }
}

impl RadarZoom {
    /// Every descriptor at its authored range, which is its default.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ranges: [
                RADAR_DESCRIPTOR.default_range,
                RADAR_DESCRIPTOR.default_range,
                MAP_DESCRIPTOR.default_range,
            ],
        }
    }

    /// The descriptor a mode selects.
    #[must_use]
    pub const fn descriptor(mode: u8) -> RadarDescriptor {
        if mode == 4 {
            MAP_DESCRIPTOR
        } else {
            RADAR_DESCRIPTOR
        }
    }

    /// The mode's current range across its pane, in world units.
    #[must_use]
    pub fn range(&self, mode: u8) -> f32 {
        match radar_descriptor_index(mode) {
            Some(index) => self.ranges[index] as f32,
            // The radar is off and has no descriptor. The default keeps a
            // caller that asks anyway from dividing by zero.
            None => RADAR_DESCRIPTOR.default_range as f32,
        }
    }

    /// `RADAR_RESET_ZOOM`, arm `0`: the descriptor's default range.
    pub fn reset(&mut self, mode: u8) {
        if let Some(index) = radar_descriptor_index(mode) {
            self.ranges[index] = Self::descriptor(mode).default_range;
        }
    }

    /// `RADAR_ZOOM_IN`, arm `1`: halve, and wrap to the **maximum** on
    /// falling below the minimum.
    pub fn zoom_in(&mut self, mode: u8) {
        let descriptor = Self::descriptor(mode);
        if let Some(index) = radar_descriptor_index(mode) {
            self.ranges[index] /= 2;
            if self.ranges[index] < descriptor.min_range {
                self.ranges[index] = descriptor.max_range;
            }
        }
    }

    /// `RADAR_ZOOM_OUT`, arm `2`: halve — the same halving — and wrap to the
    /// **minimum** on exceeding the maximum, which a halving cannot do.
    pub fn zoom_out(&mut self, mode: u8) {
        let descriptor = Self::descriptor(mode);
        if let Some(index) = radar_descriptor_index(mode) {
            self.ranges[index] /= 2;
            if self.ranges[index] > descriptor.max_range {
                self.ranges[index] = descriptor.min_range;
            }
        }
    }
}

/// The radar's pane on the frame, from the mode's descriptor rectangle:
/// mode 1 `(0.02, 0.02)`–`(0.26, 0.34)`, mode 2 `(0.13, 0)`–`(0.87, 1)`,
/// the map (mode 4) the whole frame; `None` with the radar off. The
/// client renders the world's plan into it before the HUD draws.
#[must_use]
pub fn radar_rect(space: Space, mode: u8) -> Option<Rect> {
    Some(match mode {
        1 => fraction_rect(space, 0x51f, 0x51f, 0x428f, 0x570a),
        2 => fraction_rect(space, 0x2148, 0, 0xdeb8, 0x10000),
        4 => fraction_rect(space, 0, 0, 0x10000, 0x10000),
        _ => return None,
    })
}

/// The map's frame: the original swaps its frame function for the map's
/// (`0x1004F725`), which draws the plan and the radar's overlay. **The HUD
/// pass then draws over it as ever** — the frame's tail runs it after the
/// frame function, and the map leaves the HUD flag on — less the reticle and
/// the target boxes, whose flags the map switches off; the client draws that
/// with [`draw_on`] after this. See `docs/behavior/hud.md`, *The HUD over
/// the map*.
pub fn draw_map_overlay(target: &mut Framebuffer, state: &HudState, art: &HudArtRef<'_>) {
    let size = (target.width, target.height);
    let mut canvas = FramebufferCanvas::new(target, art.colours);
    draw_map_overlay_on(&mut canvas, size, state, art);
}

/// [`draw_map_overlay`] through any canvas for a frame of `size` pixels.
pub fn draw_map_overlay_on(
    canvas: &mut dyn HudCanvas,
    size: (u32, u32),
    state: &HudState,
    art: &HudArtRef<'_>,
) {
    let space = Space::new(size.0 as i32, size.1 as i32);
    let scale = art
        .scale
        .unwrap_or_else(|| art_scale(art.art, space.height));
    let mut pen = Pen {
        canvas,
        font: &art.art.font,
        clip: None,
        scale,
    };
    if state.lifecycle == Lifecycle::Dead {
        return;
    }
    radar(&mut pen, art.art, space, state);
}

/// The radar (`0x1004F802`): the mode's pane, the view cone, the player's
/// icon and the contacts by relation, over the world's plan the client has
/// already rendered into the pane (`radar_pane_rendered`), or over a black
/// fill where it has not.
fn radar(pen: &mut Pen<'_>, art: &HudArt, space: Space, state: &HudState) {
    let Some(own) = radar_rect(space, state.radar_mode) else {
        return;
    };
    // **A transition's rectangle in place of the pane's**, as
    // `0x10051139` swaps the descriptor's live rectangle for the frame; the
    // range readout keeps its place, which was converted into the live
    // rectangle at load.
    let rect = match state.radar_draw {
        ElementDraw::Hidden => return,
        ElementDraw::At(rect) => rect,
        ElementDraw::Normal => own,
    };
    if !state.radar_pane_rendered {
        pen.fill(rect, 0);
    }
    let centre = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    // **The rim** (`[descriptor+0x7C]`, `0x1004BB40`, which the two radar
    // modes bind to the ellipse and the map to nothing): a circle
    // inscribed in the pane's width, `width/2 − 1` across and that times
    // the display's pixel aspect down, in the colour table's entry 12,
    // which is 2. See [`pixel_aspect`].
    let radius = rect.width / 2 - 1;
    let aspect = pixel_aspect(space);
    let rim_y = ((radius as f32) * aspect).round() as i32;
    if state.radar_mode != 4 && radius > 0 && rim_y > 0 {
        ellipse(pen, centre, radius, rim_y, 2);
    }
    // `0x1004C4A0`: units per pixel is the range over the pane's width.
    let per_unit = rect.width as f32 / state.radar_range.max(1.0);
    // **The view cone** (`0x10050677`): two lines from the centre at the
    // aim's bearing ± the field's half-angle — 45°, the view block's `K`
    // of 1 — in the colour table's entry 11, which is 1 on every
    // descriptor. The bearing is `player->+0x20->+0xC`, an angle relative
    // to the legs: the radar modes take it as it is, and the map, whose
    // plan is north-up, adds the legs' heading `+0x60` (`0x1004F8C2`).
    // It is read as the torso's twist, the cockpit's own aim.
    //
    // **Clockwise from the pane's top, which is the pilot's right.** The
    // pane's right is the camera's right, `−X` when facing `+Z`
    // (`math::view_convention`), and a heading grows toward `+X`, so a
    // twist to a larger heading swings the cone toward the pane's left:
    // hence the sign.
    let aim = if state.radar_mode == 4 {
        -(state.heading_degrees + state.torso_twist_degrees)
    } else {
        -state.torso_twist_degrees
    };
    // **The cone reaches the rim**, not the pane's corner: `0x10050677`
    // asks `[descriptor+0x88]` for the point on the boundary at the
    // angle, which for the radar modes is the ellipse above and for the
    // map the rectangle's edge.
    let (reach_x, reach_y) = if state.radar_mode == 4 {
        (rect.width as f32 / 2.0, rect.height as f32 / 2.0)
    } else {
        (radius as f32, rim_y as f32)
    };
    for sign in [-1.0_f32, 1.0] {
        let angle = (aim + sign * 45.0_f32).to_radians();
        let to = (
            centre.0 + (angle.sin() * reach_x) as i32,
            centre.1 - (angle.cos() * reach_y) as i32,
        );
        pen.line(centre, to, 1);
    }
    // **A blip is inside when it is inside the rim** (`0x1004BC7A`, the
    // `[descriptor+0x80]` the blip draw `0x1004FE80` gates on):
    // `dx² + (dy/aspect)² ≤ radius²`, and one outside is not drawn at all
    // — only the target's off-rim marker is, clamped onto the boundary
    // (`0x100503B4` through `[descriptor+0x84]`). The map keeps the
    // rectangle, which is the boundary its descriptor binds.
    let circular = state.radar_mode != 4 && radius > 0 && rim_y > 0;
    let (half_w, half_h) = (rect.width / 2, rect.height / 2);
    // Whether a point in the radar's frame is inside, and where it is drawn:
    // at its place, or clamped onto the boundary along its bearing.
    let place = |east: f32, north: f32| {
        let dx = (east * per_unit) as i32;
        let dy = -(north * per_unit) as i32;
        let inside = if circular {
            let up = dy as f32 / aspect;
            (dx * dx) as f32 + up * up <= (radius * radius) as f32
        } else {
            dx.abs() < half_w && dy.abs() < half_h
        };
        let at = if inside {
            (centre.0 + dx, centre.1 + dy)
        } else if circular {
            // Onto the ellipse, along the bearing.
            let up = dy as f32 / aspect;
            let length = ((dx * dx) as f32 + up * up).sqrt().max(1.0);
            let scale = radius as f32 / length;
            (
                centre.0 + (dx as f32 * scale) as i32,
                centre.1 + (dy as f32 * scale) as i32,
            )
        } else {
            let scale = (half_w as f32 / dx.abs().max(1) as f32)
                .min(half_h as f32 / dy.abs().max(1) as f32);
            (
                centre.0 + (dx as f32 * scale) as i32,
                centre.1 + (dy as f32 * scale) as i32,
            )
        };
        (inside, at)
    };
    // **The nav points first** (`0x100504B4`, which the overlay
    // `0x1004FD8C` calls before its mode test, so the map draws them too):
    // each inside the boundary in its shape, none past it. The client leaves
    // both lists empty under the Enhanced HUD, whose map this drawing also
    // is (see `HudState::radar_nav_points`).
    for nav in state.radar_nav_points.iter().flatten() {
        let (inside, (x, y)) = place(nav.east, nav.north);
        if inside && let Some(shape) = art.shape(radar_nav_shape(nav.reached)) {
            pen.blit(shape, x, y);
        }
    }
    if let Some(shape) = art.shape(RUSERGP) {
        pen.blit(shape, centre.0, centre.1);
    }
    for contact in state.contacts.iter().flatten() {
        let (inside, (x, y)) = place(contact.east, contact.north);
        if let Some(id) = blip_shape(contact, inside)
            && let Some(shape) = art.shape(id)
        {
            pen.blit(shape, x, y);
        }
    }
    // **The held nav point last** (`0x10050131`, the target draw's marker
    // arm): over its blip inside the boundary, and clamped onto the
    // boundary past it.
    if let Some(nav) = state.radar_nav_target {
        let (inside, (x, y)) = place(nav.east, nav.north);
        if let Some(shape) = art.shape(held_nav_shape(nav.reached, inside)) {
            pen.blit(shape, x, y);
        }
    }
    range_readout(pen, own, state);
}

/// `[0x1009E90C]+0x44`, set by `0x1005B5B0` as `4/3 × height / width` of
/// the display mode: **the vertical pixels an equal horizontal span
/// covers**, which is 1 for the original's 640×480 on a 4:3 screen. The
/// radar's rim, its inside test and the target box's half-height
/// (`0x1001C615`) are all measured across and then scaled by it.
fn pixel_aspect(space: Space) -> f32 {
    (4.0 / 3.0) * space.height as f32 / space.width.max(1) as f32
}

/// `0x1007E722` as `0x1004BB40` calls it: a one-pixel ellipse outline
/// about `centre`, `rx` across and `ry` down, by the midpoint rule.
fn ellipse(pen: &mut Pen<'_>, centre: (i32, i32), rx: i32, ry: i32, colour: u8) {
    let steps = (4 * (rx + ry)).max(8);
    let mut previous: Option<(i32, i32)> = None;
    for step in 0..=steps {
        let angle = std::f32::consts::TAU * step as f32 / steps as f32;
        let point = (
            centre.0 + (rx as f32 * angle.cos()).round() as i32,
            centre.1 + (ry as f32 * angle.sin()).round() as i32,
        );
        if previous != Some(point) {
            pen.line(point, point, colour);
        }
        previous = Some(point);
    }
}

/// `0x10050909`: the radar's range readout, `"%s%3.1lf%s"` with the
/// descriptor's prefix `+0x3C`, **half the range** — the radius the rim
/// stands for — and `+0x54` `km` past 100,000 units or `+0x50` `m` under
/// it, at the descriptor's `+0x60`/`+0x64`, which `0x1004F2B0` has
/// converted from 16.16 fractions of the pane's size into pixels inside
/// it. On the shipped descriptors that is `R: ` for the two radar modes
/// and `Range: ` for the map, so the default radar reads `R: 1.0km`.
fn range_readout(pen: &mut Pen<'_>, rect: Rect, state: &HudState) {
    let (prefix, origin) = match state.radar_mode {
        1 => ("R: ", [0, 0x0a3d]),
        2 => ("R: ", [0x147b, 0x2148]),
        4 => ("Range: ", [0x28f, 0x28f]),
        _ => return,
    };
    let radius = state.radar_range / 2.0;
    let text = if radius >= 100_000.0 {
        format!("{prefix}{:>3.1}km", radius / 100_000.0)
    } else {
        format!("{prefix}{:>3.1}m", radius / 100.0)
    };
    let x = rect.x + ((rect.width as i64 * origin[0]) >> 16) as i32;
    let y = rect.y + ((rect.height as i64 * origin[1]) >> 16) as i32;
    pen.text_at(x, y, &text, TEXT_DEFAULT);
}

/// The colour the target readout draws a name in (`0x10065E8C`–`0x10065F40`).
///
/// **A navigation marker is 2, or 1 once it has been reached** — the same
/// `0x20` bit the pane's two sprites turn on (`0x10065F29`), and the one
/// place in the HUD where being identified changes a colour rather than a
/// shape.
///
/// **An actor or a static takes its relation's**, and the three are 14, 10
/// and 6 for relation 0, 1 and 2. Those codes are pinned by the target box's
/// own art rather than by a name: relation 1 draws the `E` corner set
/// (`TGTGP1E`) and the `TGTOFFE` edge marker, relation 2 the `N` set and
/// `TGTOFFN` (`0x10033F90`, `0x10033F00`). So **enemy is 10 and neutral 6**,
/// which is the way round this client had them before 2026-09-06 — it drew
/// an enemy in the neutral's colour and a neutral in the enemy's.
fn readout_colour(kind: TargetKind, relation: Relation, identified: bool) -> u8 {
    if kind == TargetKind::NavPoint {
        return if identified { 1 } else { 2 };
    }
    match relation {
        Relation::Friendly => 14,
        Relation::Enemy => 10,
        Relation::Neutral => 6,
    }
}

/// The target pane's shape for a navigation marker (`0x10066249`):
/// `VTGT_NR` once the marker's `0x20` bit is set — it has been reached —
/// and `VTGT_NP` until then.
fn navpoint_pane_shape(identified: bool) -> u16 {
    if identified { VTGT_NR } else { VTGT_NP }
}

/// Which marker an off-screen target draws (`0x100338D9`'s three arms):
/// the relation's own for an actor or a static, and `TGTOFFF` for a
/// navigation marker, whose arm at `0x1003399B` loads that shape outright
/// and never asks for a relation.
fn off_screen_shape(kind: TargetKind, relation: Relation) -> u16 {
    if kind == TargetKind::NavPoint {
        return TGTOFFF;
    }
    match relation {
        Relation::Friendly => TGTOFFF,
        Relation::Enemy => TGTOFFE,
        Relation::Neutral => TGTOFFN,
    }
}

/// Which blip a contact draws, from the descriptor's table at `0x1009E310`.
fn blip_shape(contact: &Contact, inside: bool) -> Option<u16> {
    if !inside {
        return contact.is_target.then_some(match contact.relation {
            Relation::Friendly => RTGTOFF,
            Relation::Enemy => RTGTOFE,
            Relation::Neutral => RTGTOFN,
        });
    }
    Some(match (contact.kind, contact.is_target, contact.relation) {
        // No contact is a nav point: the radar draws those from its own
        // lists, and these two arms answer as that drawing does.
        (TargetKind::NavPoint, true, _) => held_nav_shape(false, true),
        (TargetKind::NavPoint, false, _) => radar_nav_shape(false),
        (_, true, Relation::Friendly) => RTGTGTF,
        (_, true, Relation::Enemy) => RTGTGTE,
        (_, true, Relation::Neutral) => RTGTGTN,
        (_, false, Relation::Friendly) => RGPF,
        (_, false, Relation::Enemy) => RGPE,
        (_, false, Relation::Neutral) => RGPN,
    })
}

/// **A nav point's radar blip** (`0x100504B4`): the descriptor table's
/// entry 12, `RTGTNP`, or entry 13, `RRTGTNP`, once the marker is reached
/// (`0x100500F1`). The loop reads them at `+0x30` and `+0x34` of the table,
/// the same on all three descriptors (`0x1009E310`, `0x1009E368`,
/// `0x1009E3C0`). Their names say *target*; the loop draws them for every
/// nav point.
fn radar_nav_shape(reached: bool) -> u16 {
    if reached { RRTGTNP } else { RTGTNP }
}

/// **The held nav point's mark** (`0x10050131`, the marker arm): row 5 of
/// the table, entry 15, `RNP`, or entry 16, `RRNP`, once reached, inside
/// the boundary; past it, row 6's first entry, `RTGTOFF` (18), the
/// friendly's off-rim mark, whatever the marker.
fn held_nav_shape(reached: bool, inside: bool) -> u16 {
    match (inside, reached) {
        (false, _) => RTGTOFF,
        (true, false) => RNP,
        (true, true) => RRNP,
    }
}

/// A rectangle from 16.16 fractions of the frame, `x0 y0 x1 y1`.
fn fraction_rect(space: Space, x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
    let w = i64::from(space.width - 1);
    let h = i64::from(space.height - 1);
    let left = ((w * x0) >> 16) as i32;
    let top = ((h * y0) >> 16) as i32;
    let right = ((w * x1) >> 16) as i32;
    let bottom = ((h * y1) >> 16) as i32;
    Rect::new(left, top, right - left + 1, bottom - top + 1)
}

/// The elements a state fills, for a test that counts them.
#[must_use]
pub fn target_state_for_test(relation: Relation, screen: TargetScreen) -> TargetState {
    TargetState {
        relation,
        kind: TargetKind::Actor,
        name: *b"TESTMECH\0\0\0\0\0\0\0\0\0\0\0\0\0",
        distance_units: 120_000.0,
        screen: Some(screen),
        sections: None,
        destroyed: false,
        identified: false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn objective_wrapping_preserves_words_and_long_tokens() {
        let width = |s: &str| s.chars().count() as i32;
        assert_eq!(
            super::objective_rows("Recon Shutdown Mechs: In progress", 18, width),
            ["Recon Shutdown", "Mechs: In progress"]
        );
        assert_eq!(
            super::objective_rows("ABCDEFGHIJ", 4, width),
            ["ABCD", "EFGH", "IJ"]
        );
        assert_eq!(super::objective_rows("A", 0, width), ["A"]);
        assert!(super::objective_rows("  ", 10, width).is_empty());
    }

    use super::*;
    use crate::hud::{Contact, TargetScreen};
    use mercs_assets::hud_art::{CockpitLayout, DecodedFrame, HudFont, HudLayout, Shape};
    use std::collections::HashMap;

    /// A 3×3 shape of one colour, centred on its point.
    fn dot(colour: u8) -> Shape {
        Shape {
            frame: DecodedFrame {
                width: 3,
                height: 3,
                left: -1,
                top: -1,
                hotspot: (1, 1),
                pixels: vec![Some(colour); 9],
            },
        }
    }

    fn art() -> HudArt {
        let mut shapes = HashMap::new();
        for id in mercs_assets::hud_art::SHAPES_DRAWN {
            shapes.insert(*id, dot(*id as u8 % 16 + 1));
        }
        // **A wide, ticked strip for the compass.** Ticked, because a
        // featureless block draws the same picture at every heading and a
        // clip test over two headings then measures nothing — which is
        // exactly what happened: the strip was solid, and the test only
        // found a difference at all because the wrap was placing the second
        // copy wrongly. A tick every twelfth column stands in for the
        // shipped art's bearing marks. Wide enough that its drawn width
        // exceeds element 28's rectangle, as the shipped one's does.
        shapes.insert(
            COMPASS,
            Shape {
                frame: DecodedFrame {
                    width: 180,
                    height: 4,
                    left: 0,
                    top: 0,
                    hotspot: (0, 0),
                    pixels: (0..180 * 4)
                        .map(|i| {
                            if (i % 180) % 12 == 0 {
                                Some(15)
                            } else {
                                Some(14)
                            }
                        })
                        .collect(),
                },
            },
        );
        shapes.insert(
            238,
            Shape {
                frame: DecodedFrame {
                    width: 20,
                    height: 20,
                    left: 0,
                    top: 0,
                    hotspot: (0, 0),
                    pixels: vec![Some(6); 400],
                },
            },
        );
        let mut layout = HudLayout {
            pairs: [[0; 2]; 5],
            scalars: [238, 0, 0],
            overlays: [[0; 4]; 15],
        };
        layout.overlays[0] = [10, 10, 30, 30];
        HudArt {
            resolution: 0,
            wireframe_index: 0,
            // The synthetic wireframe below is its own base variant.
            wireframe_base: (48, 48),
            font: HudFont {
                height: 7,
                glyphs: (0..128).map(|_| (5, vec![true; 35])).collect(),
            },
            shapes,
            snow: vec![dot(5), dot(9)],
            layout,
            cockpit: CockpitLayout {
                cockpit: [[0; 4]; 5],
                elements: [[0; 4]; 19],
                pair: [0; 2],
            },
        }
    }

    fn colours() -> [[u8; 3]; 256] {
        let mut table = [[0; 3]; 256];
        for (index, entry) in table.iter_mut().enumerate() {
            *entry = [index as u8, 255 - index as u8, 128];
        }
        table
    }

    fn painted(frame: &Framebuffer, rect: Rect) -> usize {
        let mut count = 0;
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                if x >= 0 && y >= 0 && x < frame.width as i32 && y < frame.height as i32 {
                    let pixel = frame.colour[(y as u32 * frame.width + x as u32) as usize];
                    if pixel != [0, 0, 0, 0] && pixel != [0, 0, 0, 255] {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// **The readout's colours**, and one of them was the wrong way round.
    /// A nav point takes 2 until it is reached and 1 after; the other two
    /// families take their relation's, and relation 1 — the `E` art, the
    /// enemy — is 10 where relation 2, the neutral, is 6.
    #[test]
    fn the_readout_colours_a_name_by_its_family_and_relation() {
        assert_eq!(
            readout_colour(TargetKind::NavPoint, Relation::Enemy, false),
            2
        );
        assert_eq!(
            readout_colour(TargetKind::NavPoint, Relation::Enemy, true),
            1
        );
        assert_eq!(
            readout_colour(TargetKind::Actor, Relation::Friendly, false),
            14
        );
        assert_eq!(
            readout_colour(TargetKind::Actor, Relation::Enemy, false),
            10
        );
        assert_eq!(
            readout_colour(TargetKind::Static, Relation::Neutral, false),
            6
        );
        assert_eq!(
            readout_colour(TargetKind::Actor, Relation::Enemy, true),
            10,
            "identification moves no colour but a marker's"
        );
    }

    /// **The flourish reaches pixels**, which is the half the tests in
    /// `hud::lock_on_tests` cannot see: those measure the state machine, and a
    /// state machine that advanced perfectly into a draw nobody called would
    /// pass every one of them.
    ///
    /// It is also the half the module cannot help with — `0x10033779` is an
    /// empty function there — so this is the one place the effect is this
    /// project's own and has to be checked as such.
    #[test]
    fn the_lock_on_flourish_draws_something_and_stops_when_it_closes() {
        let art = art();
        let colours = colours();
        let whole = Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 200,
        };
        let ink = |state: &HudState| -> usize {
            let mut frame = Framebuffer::new(320, 200);
            {
                let mut canvas = FramebufferCanvas::new(&mut frame, &colours);
                let mut pen = Pen {
                    canvas: &mut canvas,
                    font: &art.font,
                    clip: None,
                    scale: 1.0,
                };
                lock_on_flourish(&mut pen, state);
            }
            painted(&frame, whole)
        };

        let mut running = HudState {
            lock_on: crate::hud::LockOn::opened((320, 200)),
            ..HudState::default()
        };
        // One tick in, so the rectangle has closed off the frame's own edge and
        // is inside the frame to be seen.
        running.lock_on.advance((160, 100), 0.35, (320, 200));
        assert!(ink(&running) > 0, "the flourish drew nothing");

        // And a closed flourish draws nothing at all, so it does not leave a
        // rectangle on the HUD for the rest of the mission.
        let mut done = HudState {
            lock_on: crate::hud::LockOn::opened((320, 200)),
            ..HudState::default()
        };
        for _ in 0..64 {
            done.lock_on.advance((160, 100), 0.1, (320, 200));
        }
        assert!(!done.lock_on.running());
        assert_eq!(ink(&done), 0, "a closed flourish is still drawing");
    }

    /// **The marks alone are what the whole HUD draws at the aim and the
    /// target** (B9): the panels drawn with the marks left out of the state,
    /// then [`draw_marks_on`] over them, give the full draw's pixels where
    /// the radar (drawn between the box and the shot marks) does not cover a
    /// mark; the marks alone draw ink; under the Enhanced HUD, with the HUD
    /// off, or outside the running set they draw nothing; and a clip keeps
    /// them inside it.
    #[test]
    fn the_marks_alone_are_the_full_draws_marks() {
        let art = art();
        let colours = colours();
        let art_ref = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let size = (320, 200);
        let mut full = HudState {
            reticle: Some((150, 60)),
            target: Some(target_state_for_test(
                Relation::Enemy,
                TargetScreen::OnScreen {
                    x: 200,
                    y: 70,
                    half: 9,
                },
            )),
            ..HudState::default()
        };
        full.lock_on = crate::hud::LockOn::opened(size);
        full.lock_on.advance((200, 70), 0.35, size);
        let mut panels = full;
        panels.reticle = None;
        panels.lock_on = crate::hud::LockOn::default();
        if let Some(target) = panels.target.as_mut() {
            target.screen = None;
        }
        let draw = |state: &HudState, marks: Option<&HudState>| {
            let mut frame = Framebuffer::new(size.0, size.1);
            frame.colour.fill([0, 0, 0, 0]);
            {
                let mut canvas = FramebufferCanvas::new(&mut frame, &colours);
                draw_on(&mut canvas, size, state, &art_ref);
                if let Some(marks) = marks {
                    draw_marks_on(&mut canvas, size, marks, &art_ref, None);
                }
            }
            frame
        };
        let whole = draw(&full, None);
        let split = draw(&panels, Some(&full));
        let bare = draw(&panels, None);
        let radar =
            radar_rect(Space::new(320, 200), full.radar_mode).unwrap_or(Rect::new(0, 0, 0, 0));
        let outside_radar = |x: i32, y: i32| {
            x < radar.x || y < radar.y || x >= radar.x + radar.width || y >= radar.y + radar.height
        };
        let mut differ = 0;
        let mut marked = 0;
        for y in 0..200 {
            for x in 0..320 {
                let k = (y * 320 + x) as usize;
                if outside_radar(x, y) && whole.colour[k] != split.colour[k] {
                    differ += 1;
                }
                if whole.colour[k] != bare.colour[k] {
                    marked += 1;
                }
            }
        }
        assert_eq!(differ, 0, "panels then marks differ from the whole draw");
        assert!(
            marked > 0,
            "the marks left out changed nothing: the control"
        );
        let ink = |state: &HudState, clip: Option<Rect>| {
            let mut frame = Framebuffer::new(size.0, size.1);
            frame.colour.fill([0, 0, 0, 0]);
            {
                let mut canvas = FramebufferCanvas::new(&mut frame, &colours);
                draw_marks_on(&mut canvas, size, state, &art_ref, clip);
            }
            frame
        };
        let whole_rect = Rect::new(0, 0, 320, 200);
        assert!(painted(&ink(&full, None), whole_rect) > 0);
        for off in [
            HudState {
                enhanced: true,
                ..full
            },
            HudState {
                hud_on: false,
                ..full
            },
            HudState {
                lifecycle: Lifecycle::Starting,
                ..full
            },
        ] {
            assert_eq!(painted(&ink(&off, None), whole_rect), 0);
        }
        let left = Rect::new(0, 0, 175, 200);
        let clipped = ink(&full, Some(left));
        assert!(painted(&clipped, left) > 0);
        assert_eq!(painted(&clipped, Rect::new(175, 0, 145, 200)), 0);
    }

    /// **A navigation marker is not a null object.** The pane's marker arm
    /// draws one of two dedicated shapes and the `0x20` bit picks between
    /// them; `NULLOBJ`, which reads *Null Object!*, is the placeholder for an
    /// object whose damage is unknown and never belongs to a marker.
    #[test]
    fn the_target_pane_draws_a_nav_point_by_whether_it_is_reached() {
        assert_eq!(navpoint_pane_shape(false), VTGT_NP);
        assert_eq!(navpoint_pane_shape(true), VTGT_NR);
        assert_ne!(navpoint_pane_shape(false), NULLOBJ);
        assert_ne!(navpoint_pane_shape(true), NULLOBJ);
    }

    /// **An off-screen nav point is `TGTOFFF`**, whatever relation the state
    /// carries: the marker arm never reads one.
    #[test]
    fn an_off_screen_nav_point_draws_the_marker_arms_own_shape() {
        for relation in [Relation::Friendly, Relation::Enemy, Relation::Neutral] {
            assert_eq!(
                off_screen_shape(TargetKind::NavPoint, relation),
                TGTOFFF,
                "a marker at relation {relation:?}"
            );
        }
        assert_eq!(
            off_screen_shape(TargetKind::Actor, Relation::Enemy),
            TGTOFFE
        );
        assert_eq!(
            off_screen_shape(TargetKind::Static, Relation::Neutral),
            TGTOFFN
        );
        assert_eq!(
            off_screen_shape(TargetKind::Actor, Relation::Friendly),
            TGTOFFF
        );
    }

    #[test]
    fn the_design_space_scales_to_the_frame() {
        let space = Space::new(640, 480);
        assert_eq!(space.rect([0, 0, 319, 199]), Rect::new(0, 0, 640, 480));
        let one = Space::new(320, 200);
        assert_eq!(one.rect([13, 10, 80, 60]), Rect::new(13, 10, 68, 51));
    }

    #[test]
    fn the_cockpit_record_overrides_the_first_nineteen_rectangles() {
        let mut art = art();
        art.cockpit.elements[0] = [13, 10, 67, 50];
        let rects = element_rects(&art, Space::new(320, 200));
        assert_eq!(rects[0], Rect::new(13, 10, 67, 50));
        assert_eq!(rects[33], Rect::new(193, 145, 52, 35));
    }

    /// **The Command Computer draws, and it draws over a dead screen.**
    ///
    /// It is a panel rather than a HUD element, attached after the draw sets
    /// like the message bar, so a player who is looking at it does not lose
    /// it because his Mech went down.
    #[test]
    fn the_command_computer_draws_its_rows() {
        use crate::hud::{COMMAND_ROWS, CommandComputer, CommandRow};

        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let mut rows: [Option<CommandRow>; COMMAND_ROWS] = [None; COMMAND_ROWS];
        rows[0] = Some(CommandRow {
            key: 2,
            label: "Command Point 2",
            detail: "Attack",
            available: true,
        });
        rows[1] = Some(CommandRow {
            key: 3,
            label: "Command Point 3",
            detail: "NOT AVAILABLE",
            available: false,
        });
        let state = HudState {
            lifecycle: Lifecycle::Dead,
            command_computer: Some(CommandComputer {
                title: "COMMAND COMPUTER",
                rows,
                footer: "(Esc to exit)",
                highlighted: None,
            }),
            ..Default::default()
        };

        let mut frame = Framebuffer::new(640, 480);
        frame.clear([0, 0, 0, 255]);
        draw(&mut frame, &state, &reference);
        assert!(
            painted(&frame, Rect::new(0, 0, 640, 480)) > 0,
            "the menu reaches the frame with the rest of the HUD dark"
        );

        // A pad's choice fills its row.
        let chosen_state = HudState {
            command_computer: state.command_computer.map(|menu| CommandComputer {
                highlighted: Some(0),
                ..menu
            }),
            ..state
        };
        let mut chosen = Framebuffer::new(640, 480);
        chosen.clear([0, 0, 0, 255]);
        draw(&mut chosen, &chosen_state, &reference);
        let [r, g, b] = colours[usize::from(TEXT_DEFAULT)];
        let in_text_colour = |frame: &Framebuffer| {
            frame
                .colour
                .iter()
                .filter(|pixel| **pixel == [r, g, b, 255])
                .count()
        };
        assert!(in_text_colour(&chosen) > in_text_colour(&frame) * 2);

        // Closed, it draws nothing at all — the same dead screen the message
        // bar test starts from.
        let closed = HudState {
            lifecycle: Lifecycle::Dead,
            ..Default::default()
        };
        let mut bare = Framebuffer::new(640, 480);
        bare.clear([0, 0, 0, 255]);
        draw(&mut bare, &closed, &reference);
        assert_eq!(painted(&bare, Rect::new(0, 0, 640, 480)), 0);
    }

    /// **The message bar is not part of a draw set.** The module draws it
    /// from `0x1001C1C8` rather than from the HUD pass, which is exactly why
    /// the mission's ending can put a line on a dead player's screen — the
    /// state the rest of the HUD draws nothing in.
    #[test]
    fn the_message_bar_draws_over_a_dead_players_screen() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let mut bare = Framebuffer::new(640, 480);
        bare.clear([0, 0, 0, 255]);
        let mut state = HudState {
            lifecycle: Lifecycle::Dead,
            ..Default::default()
        };
        draw(&mut bare, &state, &reference);
        assert_eq!(
            painted(&bare, Rect::new(0, 0, 640, 480)),
            0,
            "a dead Mech draws nothing without a message"
        );

        let mut frame = Framebuffer::new(640, 480);
        frame.clear([0, 0, 0, 255]);
        state.messages.set(0, "Exiting Mission Area...");
        draw(&mut frame, &state, &reference);
        assert!(
            painted(&frame, Rect::new(0, 0, 640, 40)) > 0,
            "the top slot draws even though the HUD does not"
        );
    }

    /// **The plate spans the frame**, whatever the window's width. The
    /// original's screen is always one of the three authored sizes and its
    /// plate is exactly as wide; magnifying the art by the height-driven
    /// scale instead leaves it ending short of the edge, which is what a
    /// 957-wide window showed.
    #[test]
    fn the_message_plate_reaches_both_edges_of_any_frame() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        // Wider than any authored variant, and not a multiple of one.
        for width in [641, 957, 1100] {
            let mut frame = Framebuffer::new(width as u32, 635);
            frame.clear([0, 0, 0, 255]);
            let mut state = HudState {
                lifecycle: Lifecycle::Dead,
                ..Default::default()
            };
            state.messages.set(0, " ");
            draw(&mut frame, &state, &reference);
            assert!(
                painted(&frame, Rect::new(width - 2, 0, 2, 3)) > 0,
                "the plate stops short of the right edge at {width} wide"
            );
            assert!(painted(&frame, Rect::new(0, 0, 2, 3)) > 0, "and the left");
        }
    }

    /// Slot `0` goes to the top of the frame and slot `1` to the bottom,
    /// which is the only difference the layout makes between them
    /// (`0x10042C67`'s sign).
    #[test]
    fn the_two_message_slots_take_the_top_and_the_bottom() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let mut state = HudState {
            lifecycle: Lifecycle::Dead,
            ..Default::default()
        };

        let mut top = Framebuffer::new(640, 480);
        top.clear([0, 0, 0, 255]);
        state.messages.set(0, "top line");
        draw(&mut top, &state, &reference);
        assert!(painted(&top, Rect::new(0, 0, 640, 40)) > 0);
        assert_eq!(painted(&top, Rect::new(0, 440, 640, 40)), 0);

        let mut bottom = Framebuffer::new(640, 480);
        bottom.clear([0, 0, 0, 255]);
        let mut lower = HudState {
            lifecycle: Lifecycle::Dead,
            ..Default::default()
        };
        lower.messages.set(1, "bottom line");
        draw(&mut bottom, &lower, &reference);
        assert_eq!(painted(&bottom, Rect::new(0, 0, 640, 40)), 0);
        assert!(painted(&bottom, Rect::new(0, 440, 640, 40)) > 0);
    }

    #[test]
    fn every_element_of_a_full_state_draws_something() {
        let art = art();
        let colours = colours();
        let mut frame = Framebuffer::new(640, 480);
        frame.clear([0, 0, 0, 255]);
        let mut state = HudState::default();
        for (index, weapon) in state.weapons.iter_mut().enumerate().take(4) {
            *weapon = WeaponState {
                present: true,
                ready: true,
                selected: index == 0,
                rounds: Some(12),
                name: *b"cLRM20\0\0",
                group: 0,
                phase: WeaponPhase::Ready,
                ..WeaponState::default()
            };
        }
        state.heat = 60.0;
        state.heat_rate = 0.5;
        state.jump_fuel = Some(0.5);
        state.speed_kph = 64;
        state.heading_degrees = 45.0;
        state.torso_twist_degrees = 20.0;
        state.reticle = Some((320, 240));
        state.target = Some(target_state_for_test(
            Relation::Enemy,
            TargetScreen::OnScreen {
                x: 300,
                y: 200,
                half: 20,
            },
        ));
        state.contacts[0] = Some(Contact {
            east: 20_000.0,
            north: 30_000.0,
            relation: Relation::Enemy,
            is_target: true,
            kind: TargetKind::Actor,
            facing_degrees: None,
            id: 0,
        });
        state.contacts[1] = Some(Contact {
            east: -10_000.0,
            north: -5_000.0,
            relation: Relation::Friendly,
            is_target: false,
            kind: TargetKind::Actor,
            facing_degrees: None,
            id: 0,
        });
        let mut objectives = crate::hud::ObjectiveText::default();
        objectives.push("Primary: In progress");
        state.objectives = Some(objectives);
        state.masc = true;
        state.autopilot = true;
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        draw(&mut frame, &state, &reference);
        let space = Space::new(640, 480);
        let rects = element_rects(&art, space);
        // The weapon columns, the panes, the readouts.
        for element in [3, 2, 17, 22, 26, 32, 33, 18, 19, 21, 23, 28] {
            assert!(
                painted(&frame, rects[element]) > 0,
                "element {element} at {:?} drew nothing",
                rects[element]
            );
        }
        // The reticle at its point, a corner of the target box, the radar.
        assert!(painted(&frame, Rect::new(319, 239, 3, 3)) > 0, "reticle");
        assert!(
            painted(&frame, Rect::new(279, 179, 3, 3)) > 0,
            "target corner"
        );
        let radar = fraction_rect(space, 0x51f, 0x51f, 0x428f, 0x570a);
        assert!(painted(&frame, radar) > 3, "radar cone and blips");
    }

    /// **The kills line** draws in element 29 in a net game, under the
    /// recovered HUD and under the Enhanced, and nothing there in single
    /// player (`None`) or in a set other than the running one.
    #[test]
    fn the_kills_line_is_a_net_games() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let rects = element_rects(&art, Space::new(640, 480));
        let drawn = |kills: Option<i32>, enhanced: bool, lifecycle: Lifecycle| {
            let mut frame = Framebuffer::new(640, 480);
            frame.clear([0, 0, 0, 255]);
            let state = HudState {
                kills,
                enhanced,
                lifecycle,
                show_weapons: false,
                radar_mode: 0,
                // Every pane off: pane 17's top edge is element 29's last row.
                pane_modes: [0; crate::hud::PANE_COUNT],
                ..HudState::default()
            };
            draw(&mut frame, &state, &reference);
            painted(&frame, rects[29])
        };
        assert!(drawn(Some(1), false, Lifecycle::Running) > 0);
        assert!(drawn(Some(-2), true, Lifecycle::Running) > 0);
        assert_eq!(drawn(None, false, Lifecycle::Running), 0);
        assert_eq!(drawn(Some(1), false, Lifecycle::Dead), 0);
    }

    /// **The MASC's word is the original HUD's**: element 23 draws it while
    /// it is engaged, and nothing under the Enhanced HUD, whose weapon table
    /// stands there and whose own word is over its speed bar.
    #[test]
    fn the_masc_word_is_the_original_huds() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let rects = element_rects(&art, Space::new(640, 480));
        let drawn = |masc: bool, enhanced: bool| {
            let mut frame = Framebuffer::new(640, 480);
            frame.clear([0, 0, 0, 255]);
            let state = HudState {
                masc,
                enhanced,
                show_weapons: false,
                radar_mode: 0,
                pane_modes: [0; crate::hud::PANE_COUNT],
                ..HudState::default()
            };
            draw(&mut frame, &state, &reference);
            painted(&frame, rects[23])
        };
        assert!(drawn(true, false) > 0);
        assert_eq!(drawn(false, false), 0);
        assert_eq!(drawn(true, true), 0, "not over the Enhanced HUD's table");
    }

    /// **The original objectives pane is the original HUD's**: element 19
    /// draws the mission's lines under it and nothing under the Enhanced HUD,
    /// whose F12 list is its own.
    #[test]
    fn the_original_objectives_pane_is_not_drawn_under_the_enhanced_hud() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let rects = element_rects(&art, Space::new(640, 480));
        let drawn = |enhanced: bool, shown: bool| {
            let mut frame = Framebuffer::new(640, 480);
            frame.clear([0, 0, 0, 255]);
            let mut objectives = crate::hud::ObjectiveText::default();
            objectives.push("Primary: In progress");
            let state = HudState {
                objectives: shown.then_some(objectives),
                enhanced,
                show_weapons: false,
                radar_mode: 0,
                pane_modes: [0; crate::hud::PANE_COUNT],
                ..HudState::default()
            };
            draw(&mut frame, &state, &reference);
            painted(&frame, rects[19])
        };
        assert!(drawn(false, true) > 0, "the original HUD draws the pane");
        assert_eq!(drawn(true, true), 0, "the Enhanced HUD does not");
        assert_eq!(drawn(false, false), 0, "no pane when objectives are hidden");
    }

    /// The pane's rectangle per mode: the two radar sizes, the map's whole
    /// frame, and nothing with the radar off.
    #[test]
    fn the_radar_pane_follows_the_mode() {
        let space = Space::new(960, 600);
        assert_eq!(radar_rect(space, 1), Some(Rect::new(19, 11, 231, 193)));
        assert_eq!(radar_rect(space, 4), Some(Rect::new(0, 0, 960, 600)));
        assert_eq!(radar_rect(space, 0), None);
        let large = radar_rect(space, 2).unwrap();
        assert_eq!((large.y, large.height), (0, 600));
        assert_eq!(radar_range(1), 200_000.0);
        assert_eq!(radar_range(4), 100_000.0);
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_zoom_in_fixture_holds() {
        // the_radar_zoom_in_cycles_and_wraps_to_the_maximum
        // **The zoom cycles inward on the in key**: halve, halve, halve, and on
        // the press that would go below the minimum, wrap to the *maximum*. Four
        // values, not a slider.
        {
            let mut zoom = RadarZoom::new();
            let mut seen = Vec::new();
            for _ in 0..5 {
                zoom.zoom_in(1);
                seen.push(zoom.range(1));
            }
            assert_eq!(
                seen,
                vec![100_000.0, 50_000.0, 400_000.0, 200_000.0, 100_000.0],
                "the_radar_zoom_in_cycles_and_wraps_to_the_maximum"
            );
        }
        // the_map_zooms_on_its_own_descriptor
        // Each descriptor keeps its own range, and the map's differs in every
        // figure: it opens at 100,000 and its maximum *is* its default, so its
        // zoom-in wrap puts it straight back where it started.
        {
            let mut zoom = RadarZoom::new();
            zoom.zoom_in(4);
            assert_eq!(
                zoom.range(4),
                50_000.0,
                "the_map_zooms_on_its_own_descriptor"
            );
            assert_eq!(
                zoom.range(1),
                200_000.0,
                "the_map_zooms_on_its_own_descriptor: the radar was not moved"
            );
            zoom.zoom_in(4);
            zoom.zoom_in(4);
            assert_eq!(
                zoom.range(4),
                12_500.0,
                "the_map_zooms_on_its_own_descriptor"
            );
            zoom.zoom_in(4);
            assert_eq!(
                zoom.range(4),
                100_000.0,
                "the_map_zooms_on_its_own_descriptor: wrapping to the map's maximum"
            );
        }
        // a_reset_restores_the_default_and_the_radar_off_zooms_nothing
        // A reset restores the descriptor's default, and the radar being off is
        // the original's null descriptor: the zoom does nothing at all.
        {
            let mut zoom = RadarZoom::new();
            zoom.zoom_in(2);
            zoom.zoom_in(2);
            assert_eq!(
                zoom.range(2),
                50_000.0,
                "a_reset_restores_the_default_and_the_radar_off_zooms_nothing"
            );
            zoom.reset(2);
            assert_eq!(
                zoom.range(2),
                200_000.0,
                "a_reset_restores_the_default_and_the_radar_off_zooms_nothing"
            );

            let mut off = RadarZoom::new();
            off.zoom_in(0);
            assert_eq!(
                off,
                RadarZoom::new(),
                "a_reset_restores_the_default_and_the_radar_off_zooms_nothing"
            );
        }
    }

    /// **The out key halves too**, and its wrap is unreachable, so the range
    /// shrinks without bound. That is the code as read at `0x10050C74` and it
    /// is asserted so a later reader cannot mistake a fix for the recovery.
    #[test]
    fn the_radar_zoom_out_halves_as_well_and_never_wraps() {
        let mut zoom = RadarZoom::new();
        zoom.zoom_out(1);
        assert_eq!(zoom.range(1), 100_000.0, "out shrinks exactly as in does");
        for _ in 0..30 {
            zoom.zoom_out(1);
        }
        assert_eq!(
            zoom.range(1),
            0.0,
            "the halving reaches zero; the original divides by it at 0x10050CA3"
        );
    }

    /// The panes whose mode is a view: the ones in modes 3 to 7, each with
    /// its element's rectangle, and none at the opening modes.
    #[test]
    fn the_view_panes_are_the_ones_in_a_camera_mode() {
        let art = art();
        let space = Space::new(640, 480);
        let mut modes = crate::hud::PANE_OPENING_MODES;
        modes[0] = 3;
        modes[1] = 9;
        modes[4] = 7;
        modes[5] = 6;
        let clear = [false; crate::hud::PANE_COUNT];
        let panes = view_panes(&art, space, &modes, &clear);
        let rects = element_rects(&art, space);
        assert_eq!(
            panes,
            vec![(3, rects[2]), (7, rects[31]), (6, rects[32])],
            "the bottom-right pane, the blank pane and the heat dial's, in table order"
        );
        let opening = view_panes(&art, space, &crate::hud::PANE_OPENING_MODES, &clear);
        assert_eq!(
            opening,
            vec![(8, rects[17])],
            "the target pane opens in mode 8"
        );
        // A pane sensor damage blanks is not rendered into.
        let mut blanked = clear;
        blanked[1] = true;
        assert!(view_panes(&art, space, &crate::hud::PANE_OPENING_MODES, &blanked).is_empty());
        assert_eq!(crate::hud::PANE_MODE_COUNT, 14);
    }

    /// **The start-up labels a slot at its corner once its period passes**,
    /// and draws nothing of the running set: no rounds, no compass, no
    /// reticle.
    #[test]
    fn the_start_up_labels_the_weapon_slots_at_their_corners() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let space = Space::new(640, 480);
        let rects = element_rects(&art, space);
        let mut state = HudState {
            lifecycle: Lifecycle::Starting,
            radar_mode: 0,
            pane_draws: [ElementDraw::Hidden; crate::hud::PANE_COUNT],
            ..HudState::default()
        };
        for slot in [0, 7] {
            state.weapons[slot] = WeaponState {
                present: true,
                rounds: Some(20),
                ..WeaponState::default()
            };
            state.weapons[slot].name[..3].copy_from_slice(b"LRM");
        }
        state.weapon_labels[7] = true;
        let mut frame = Framebuffer::new(640, 480);
        draw(&mut frame, &state, &reference);
        let pixel = frame.colour[(rects[10].y as u32 * 640 + rects[10].x as u32) as usize];
        let [r, g, b] = colours[usize::from(TEXT_DEFAULT)];
        assert_eq!(
            pixel,
            [r, g, b, 255],
            "the label's first glyph at the corner"
        );
        assert_eq!(
            painted(&frame, rects[3]),
            0,
            "slot 0's period has not passed"
        );
        assert_eq!(
            painted(&frame, Rect::new(0, 0, 640, 480)),
            painted(&frame, rects[10]),
            "nothing but the one label"
        );
    }

    /// **A transition's rectangle in place of the radar's**: the rim is
    /// drawn in it, the range readout stays where it was.
    #[test]
    fn the_radar_draws_into_a_transitions_rectangle() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let space = Space::new(640, 480);
        let own = radar_rect(space, 1).unwrap();
        let at = Rect::new(0, 0, 40, 40);
        let state = HudState {
            lifecycle: Lifecycle::Starting,
            pane_draws: [ElementDraw::Hidden; crate::hud::PANE_COUNT],
            radar_draw: ElementDraw::At(at),
            ..HudState::default()
        };
        let mut frame = Framebuffer::new(640, 480);
        draw(&mut frame, &state, &reference);
        assert!(painted(&frame, at) > 20, "the rim, the cone and the icon");
        let beyond = Rect::new(at.x + at.width + 4, own.y + own.height / 2, 40, 4);
        assert_eq!(painted(&frame, beyond), 0, "nothing at the radar's own rim");
        let hidden = HudState {
            radar_draw: ElementDraw::Hidden,
            ..state
        };
        let mut frame = Framebuffer::new(640, 480);
        draw(&mut frame, &hidden, &reference);
        assert_eq!(painted(&frame, own), 0);
    }

    /// **Element 20's line**, drawn over a dead Mech's otherwise empty HUD,
    /// in 11 for an enemy and 14 for a friend.
    #[test]
    fn the_tracking_line_is_drawn_for_a_dead_mech() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let space = Space::new(640, 480);
        let rect = element_rects(&art, space)[20];
        let (x, y) = text_origin(20, rect);
        let mut name = [0; crate::hud::TARGET_NAME];
        name[..6].copy_from_slice(b"Jenner");
        for (relation, ink) in [
            (Relation::Enemy, BAR_HIGH),
            (Relation::Friendly, TEXT_DEFAULT),
        ] {
            let state = HudState {
                lifecycle: Lifecycle::Dead,
                tracking: Some(crate::hud::TrackingLine {
                    name,
                    dead: true,
                    relation,
                }),
                ..HudState::default()
            };
            let mut frame = Framebuffer::new(640, 480);
            draw(&mut frame, &state, &reference);
            let [r, g, b] = colours[usize::from(ink)];
            assert_eq!(
                frame.colour[(y as u32 * 640 + x as u32) as usize],
                [r, g, b, 255]
            );
            assert!(painted(&frame, rect) > 0);
        }
    }

    /// **A blanked pane is the static's frame at its corner and nothing
    /// else**: no fill, no outline, and the frame the state names.
    #[test]
    fn a_blanked_pane_shows_the_static_frame() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: Some(1.0),
        };
        let space = Space::new(640, 480);
        let rect = element_rects(&art, space)[17];
        let pixel = |frame: &Framebuffer, x: i32, y: i32| {
            frame.colour[(y as u32 * frame.width + x as u32) as usize]
        };
        for (frame_index, ink) in [(0, 5u8), (1, 9), (2, 5)] {
            let mut frame = Framebuffer::new(640, 480);
            let mut state = HudState {
                snow_frame: frame_index,
                ..HudState::default()
            };
            state.pane_blanked[1] = true;
            draw(&mut frame, &state, &reference);
            let [r, g, b] = colours[usize::from(ink)];
            assert_eq!(pixel(&frame, rect.x, rect.y), [r, g, b, 255]);
            assert_eq!(
                painted(&frame, rect),
                9,
                "the three-pixel test frame alone; no outline"
            );
        }
    }

    /// A pane the client has already rendered the plan into is not filled
    /// over: only the cone, the icon and the blips paint.
    #[test]
    fn a_rendered_radar_pane_is_not_filled() {
        let art = art();
        let colours = colours();
        let space = Space::new(640, 480);
        let rect = radar_rect(space, 1).unwrap();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let mut filled = Framebuffer::new(640, 480);
        filled.clear([0, 0, 0, 255]);
        let state = HudState::default();
        draw(&mut filled, &state, &reference);
        let mut rendered = Framebuffer::new(640, 480);
        rendered.clear([0, 0, 0, 255]);
        let state = HudState {
            radar_pane_rendered: true,
            ..HudState::default()
        };
        draw(&mut rendered, &state, &reference);
        let overlay = painted(&rendered, rect);
        assert!(overlay > 0, "the cone and the icon paint");
        assert!(
            overlay * 4 < rect.width as usize * rect.height as usize,
            "the pane is not filled: {overlay} of {} painted",
            rect.width * rect.height
        );
        assert!(painted(&filled, rect) >= overlay);
    }

    /// The cone swings with the twist, toward the pane's left for a twist
    /// to a larger heading, and the map adds the legs' heading.
    #[test]
    fn the_cone_follows_the_torso_and_the_map_is_north_up() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(640, 480);
        // How far the cone reaches to either side of the mode's own pane
        // centre. **Measured in the cone's own colour**, the descriptor's
        // table entry 11, which is 1: the rim, the icon and the range
        // readout share the pane and would swamp a count of everything
        // painted. **The map is measured through its own frame**
        // (`draw_map_overlay`), which is what the client draws for it, and
        // over its own rectangle — the whole screen — not the small
        // pane's.
        let reach = |state: HudState| {
            let rect = radar_rect(space, state.radar_mode).expect("a radar mode has a pane");
            let centre_x = rect.x + rect.width / 2;
            let mut frame = Framebuffer::new(640, 480);
            frame.clear([0, 0, 0, 255]);
            if state.radar_mode == 4 {
                draw_map_overlay(&mut frame, &state, &reference);
            } else {
                draw(&mut frame, &state, &reference);
            }
            let (mut min_x, mut max_x) = (i32::MAX, i32::MIN);
            for y in rect.y..rect.y + rect.height {
                for x in rect.x..rect.x + rect.width {
                    let pixel = frame.colour[(y as u32 * frame.width + x as u32) as usize];
                    if [pixel[0], pixel[1], pixel[2]] == colours[1] {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                    }
                }
            }
            assert!(min_x <= max_x, "the cone painted nothing in the pane");
            (centre_x - min_x, max_x - centre_x)
        };
        let (l, r) = reach(HudState {
            radar_pane_rendered: true,
            torso_twist_degrees: 0.0,
            ..HudState::default()
        });
        assert!(
            l.abs_diff(r) <= 2,
            "dead ahead is symmetric: {l} against {r}"
        );
        let (l, r) = reach(HudState {
            radar_pane_rendered: true,
            torso_twist_degrees: 40.0,
            ..HudState::default()
        });
        assert!(
            l > r * 2,
            "a twist toward +X swings the cone to the pane's left: {l} {r}"
        );
        let (l, r) = reach(HudState {
            radar_pane_rendered: true,
            radar_mode: 4,
            heading_degrees: -40.0,
            torso_twist_degrees: 0.0,
            ..HudState::default()
        });
        assert!(
            r > l * 2,
            "the map is north-up, so a heading toward −X aims right: {l} {r}"
        );
    }

    /// **The two copies of the compass strip tile the window exactly** — they
    /// cover every pixel of it and never overlap inside it — at every heading
    /// and at every art scale.
    ///
    /// This is the test that caught the repeating labels the owner reported.
    /// The strip is authored 716 pixels wide and the window is 272; at 960x600
    /// the art is the 640x480 set magnified by 1.25, so the strip is *drawn*
    /// 895 wide. Wrapping the second copy by the art's 716 instead of the
    /// drawn 895 leaves them overlapping by 179 pixels — two thirds of the
    /// window — and where the window sits in that overlap the strip is drawn
    /// twice at two phases, so each label appears twice, interleaved: `W N 30
    /// 03 33 06` where the strip reads `W 30 33 N 03 06`.
    ///
    /// The same figures also make the heading wrong, which is the quieter half
    /// of the fault: a degree has to be a *drawn* pixel or the strip travels
    /// four fifths of its length over a full turn and the marker sits on the
    /// wrong bearing everywhere but north.
    #[test]
    fn the_compass_strip_tiles_its_window_at_every_heading() {
        // Element 28 at 960x600, and the shipped `COMPASS` shape.
        let rect = Rect::new(345, 3, 272, 103);
        const ART_WIDTH: i32 = 716;
        // The last case is a strip only just wider than its window, which
        // the shipped art never produces — `art_scale` never goes below one
        // and the strip is always several times the window across. It is here
        // because it is the only geometry that can tell `x < rect.x` from
        // `x < 0`, and the surface-relative test is the original's; with a
        // strip four times the window either test happens to work.
        for (label, scale) in [
            ("authored size", 1.0f32),
            ("960x600", 1.25),
            ("wide", 2.5),
            ("barely wider than its window", 0.4),
        ] {
            let mut turned = 0usize;
            for step in 0..7_200 {
                let heading = step as f32 / 20.0;
                let (x, other, drawn) = compass_strip(rect, ART_WIDTH, scale, heading);
                assert!(
                    drawn > rect.width,
                    "{label}: the strip should be wider than its window"
                );
                let covers = |start: i32, at: i32| at >= start && at < start + drawn;
                for at in rect.x..rect.x + rect.width {
                    let first = covers(x, at);
                    let second = covers(other, at);
                    assert!(
                        first || second,
                        "{label}: heading {heading} leaves column {at} of {rect:?} bare, \
                         strip at {x} and {other} by {drawn}"
                    );
                    assert!(
                        !(first && second),
                        "{label}: heading {heading} draws column {at} twice, \
                         strip at {x} and {other} by {drawn}"
                    );
                }
                turned += 1;
            }
            assert_eq!(turned, 7_200);
        }
    }

    /// **A degree of heading is a drawn pixel.** A quarter turn moves the
    /// strip a quarter of its drawn length, so the bearing under the centre
    /// marker is the Mech's.
    #[test]
    fn a_quarter_turn_moves_the_compass_a_quarter_of_the_drawn_strip() {
        let rect = Rect::new(345, 3, 272, 103);
        const ART_WIDTH: i32 = 716;
        let scale = 1.25;
        let (north, _, drawn) = compass_strip(rect, ART_WIDTH, scale, 0.0);
        let (east, _, _) = compass_strip(rect, ART_WIDTH, scale, 90.0);
        assert_eq!(drawn, 895, "716 magnified by a quarter");
        assert_eq!(
            north - east,
            (drawn as f32 / 4.0).round() as i32,
            "ninety degrees is a quarter of the strip"
        );
        // And a whole turn is the whole strip, which is what makes the wrap
        // seamless.
        let (almost, _, _) = compass_strip(rect, ART_WIDTH, scale, 359.999);
        assert_eq!(north - almost, drawn, "a full turn is the whole strip");
    }

    /// The compass is confined to element 28's rectangle, because that
    /// rectangle is the surface the original blits it into
    /// (`[0x1025F0F0]+0xA4`). The strip's art is a whole 360 degrees and
    /// on a wide frame is several times the rectangle across, so the
    /// test is that **turning the Mech changes nothing outside the
    /// rectangle**: every pixel two headings differ in lies inside it.
    #[test]
    /// **The strip turns with the torso, and the band points at the legs**
    /// (the owner, 2026-09-25). Legs at 0 with the torso turned 30 shows the
    /// strip that legs at 30 untwisted shows, at the strip's left end where
    /// neither draws a marker (the twist's arrows point right, at the legs);
    /// legs at 0 untwisted shows another. And with
    /// the torso turned left, the legs lie to its right on the bearing
    /// strip, and so does the band (2026-09-28).
    fn the_compass_strip_turns_with_the_torso() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(960, 600);
        let rect = element_rects(&art, space)[28];
        let frame_for = |heading: f32, twist: f32| {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([0, 0, 0, 255]);
            draw(
                &mut frame,
                &HudState {
                    heading_degrees: heading,
                    torso_twist_degrees: twist,
                    ..HudState::default()
                },
                &reference,
            );
            frame
        };
        let end = |frame: &Framebuffer| {
            let mut pixels = Vec::new();
            for y in rect.y..rect.y + rect.height {
                for x in rect.x..rect.x + 24 {
                    pixels.push(frame.colour[(y as u32 * frame.width + x as u32) as usize]);
                }
            }
            pixels
        };
        let twisted = frame_for(0.0, 30.0);
        assert_eq!(
            end(&twisted),
            end(&frame_for(30.0, 0.0)),
            "the torso's strip"
        );
        assert_ne!(end(&twisted), end(&frame_for(0.0, 0.0)), "not the legs'");

        let band = colours[BAND as usize];
        let centre = rect.x + rect.width / 2;
        let (mut left, mut right) = (0, 0);
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                if twisted.colour[(y as u32 * twisted.width + x as u32) as usize][..3] == band[..3]
                {
                    if x < centre {
                        left += 1;
                    } else {
                        right += 1;
                    }
                }
            }
        }
        assert!(
            right > left,
            "the band points at the legs, right of a torso turned left: {left} left, {right} right"
        );
    }

    /// **Turning left reads toward west** (the owner, 2026-09-28): the strip
    /// is a bearing, rising to the right, and this client's heading rises
    /// to the left. A quarter turn left from north, by the legs or by the
    /// torso, is a bearing of 270; right, 90.
    #[test]
    fn a_left_turn_reads_west_on_the_compass() {
        let west = |b: f32| (b.rem_euclid(360.0) - 270.0).abs() < 1e-3;
        let east = |b: f32| (b.rem_euclid(360.0) - 90.0).abs() < 1e-3;
        assert!(west(compass_bearing(90.0, 0.0)), "the legs turned left");
        assert!(west(compass_bearing(0.0, 90.0)), "the torso turned left");
        assert!(east(compass_bearing(-90.0, 0.0)), "the legs turned right");
        assert!(east(compass_bearing(30.0, -120.0)), "both");
    }

    #[test]
    fn the_compass_is_clipped_to_its_own_rectangle() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(960, 600);
        let rect = element_rects(&art, space)[28];
        let frame_for = |heading: f32, twist: f32| {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([0, 0, 0, 255]);
            draw(
                &mut frame,
                &HudState {
                    heading_degrees: heading,
                    torso_twist_degrees: twist,
                    pitch_degrees: 20.0,
                    ..HudState::default()
                },
                &reference,
            );
            frame
        };
        // Only the heading moves: the twist swings the radar's cone too,
        // and this is a test of the compass alone.
        let north = frame_for(0.0, 45.0);
        let east = frame_for(90.0, 45.0);
        let mut differing = 0;
        for y in 0..600 {
            for x in 0..960 {
                let index = (y as u32 * north.width + x as u32) as usize;
                if north.colour[index] == east.colour[index] {
                    continue;
                }
                differing += 1;
                assert!(
                    x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height,
                    "the compass painted ({x}, {y}), outside {rect:?}"
                );
            }
        }
        assert!(
            differing > 100,
            "the compass drew almost nothing: {differing}"
        );
    }

    /// The speed and jets gauges are **tall, narrow and on their
    /// element's outer edge** — the pair of columns down the frame's two
    /// sides — and not the wide flat boxes this client drew until the
    /// owner's 2026-09-06 flight. Measured from the outline the original
    /// draws in colour 10, which is the only thing in that colour inside
    /// either element.
    #[test]
    fn the_gauges_stand_on_their_elements_outer_edges() {
        let art = art();
        let colours = colours();
        let space = Space::new(960, 600);
        let rects = element_rects(&art, space);
        let mut frame = Framebuffer::new(960, 600);
        frame.clear([0, 0, 0, 255]);
        draw(
            &mut frame,
            &HudState {
                speed_kph: 60,
                jump_fuel: Some(1.0),
                ..HudState::default()
            },
            &HudArtRef {
                art: &art,
                colours: &colours,
                scale: None,
            },
        );
        let outline = colours[10];
        let box_in = |rect: Rect| {
            let (mut left, mut right) = (i32::MAX, i32::MIN);
            let (mut top, mut bottom) = (i32::MAX, i32::MIN);
            for y in rect.y..rect.y + rect.height {
                for x in rect.x..rect.x + rect.width {
                    let pixel = frame.colour[(y as u32 * frame.width + x as u32) as usize];
                    if [pixel[0], pixel[1], pixel[2]] == outline {
                        left = left.min(x);
                        right = right.max(x);
                        top = top.min(y);
                        bottom = bottom.max(y);
                    }
                }
            }
            assert!(left <= right, "no gauge outline inside {rect:?}");
            (left, right, top, bottom)
        };

        // Element 22, the speed pane: the gauge on its right edge.
        let rect = rects[22];
        let (left, right, top, bottom) = box_in(rect);
        assert_eq!(
            right,
            rect.x + rect.width - 1,
            "the speed gauge is flush right"
        );
        assert!(
            right - left <= rect.width / 5,
            "the speed gauge is narrow: {} of {}",
            right - left,
            rect.width
        );
        assert!(
            bottom - top > (right - left) * 2,
            "the speed gauge stands up: {} by {}",
            right - left,
            bottom - top
        );
        assert_eq!(
            bottom,
            rect.y + rect.height - 1,
            "it sits on the element's floor"
        );

        // Element 26, the altitude pane: the jets' gauge on its left edge.
        let rect = rects[26];
        let (left, right, top, bottom) = box_in(rect);
        assert_eq!(left, rect.x, "the jets gauge is flush left");
        assert!(
            right - left <= rect.width / 5,
            "the jets gauge is narrow: {} of {}",
            right - left,
            rect.width
        );
        assert!(
            bottom - top > (right - left) * 2,
            "the jets gauge stands up: {} by {}",
            right - left,
            bottom - top
        );
    }

    /// **The speed gauge's needle is the pilot's lever**, and a full lever
    /// fills the box above its zero: `0x10029B8A` reads the pilot command
    /// block's throttle `[[actor+0x4C]+8]` over its full scale `1/64`
    /// (`0x1008731C`), not the speed. The owner, after round thirteen: the
    /// green bar "doesn't fill up to the full throttle speed of the mech".
    /// It was the speed over a stand-in 200 kph: a Catapult's 62 kph at full
    /// throttle filled 32 rows of 103.
    ///
    /// Measured down the needle's middle column, the band drawn in the
    /// needle's own colour (15 forward, 7 in reverse; its edge columns are
    /// one and two below): the rows it covers against the box's outline.
    #[test]
    fn the_speed_needle_is_the_levers_share() {
        // A gauge 102 rows high, the size a 1920x1080 frame gives it.
        let h = 102;
        let at = |lever: f32, reverse: bool, h: i32| {
            speed_needle(SpeedNeedle::settled(lever, reverse), h)
        };
        assert_eq!(at(1.0, false, h), (0, h), "full: all of it");
        assert_eq!(at(0.5, false, h), (0, 52), "half: 51, and one");
        assert_eq!(at(0.0, false, h), (0, 1), "closed: the tick");
        assert_eq!(at(1.0, true, h), (51, 52), "full reverse: half");
        assert_eq!(at(0.5, true, h), (25, 26), "half reverse");
        // Past full is full, and an odd height truncates as `ftol` does.
        assert_eq!(at(1.5, false, h), (0, h));
        assert_eq!(at(1.0, true, 33), (16, 17));
        // **Risen to the lever, a row less** (the 16.16 ease's floor stops
        // a 65536th short of a target above it); full is capped anyway.
        let risen = |lever: f32, reverse: bool| SpeedNeedle {
            rising: true,
            ..SpeedNeedle::settled(lever, reverse)
        };
        assert_eq!(speed_needle(risen(0.5, false), h), (0, 51));
        assert_eq!(speed_needle(risen(1.0, false), h), (0, h));
        assert_eq!(speed_needle(risen(0.5, true), h), (26, 27), "back up");
        // **The reverse byte picks the branch, not the sign**: a needle
        // still above the zero after the reverse key draws nothing (a
        // height under one, `0x10029E41`), as does one still below it
        // after the key is let go.
        let crossing = |eased: f32, reverse: bool| SpeedNeedle {
            eased,
            // Falling into reverse, rising out of it.
            rising: !reverse,
            ..SpeedNeedle::settled(1.0, reverse)
        };
        assert!(speed_needle(crossing(0.3, true), h).1 < 1);
        assert!(speed_needle(crossing(-0.3, false), h).1 < 1);
    }

    /// **The needle eases half its gap every 2.5 ticks**, the original's
    /// shift of 1 a draw (`0x100256B5`) at its draws' measured spacing,
    /// however often this client calls: at one call every 2.5 ticks it draws
    /// the original's own 16.16 sequence row for row; at one a tick, or at
    /// 60 Hz, it settles in the same time. Measured on a gauge 102 rows high
    /// (1920x1080): closed to full in 17 ticks (93 ms; the original's 7
    /// draws, 17.5 ticks), full to half in 15 (82 ms; its 6 draws, 15).
    #[test]
    fn the_speed_needle_eases_half_its_gap_every_two_and_a_half_ticks() {
        let h = 102;
        // The original's arithmetic: `current += (target − current) >> 1`
        // in 16.16, then `>> 16`, capped and one longer as `speed_needle`.
        let original = |from: i32, to: i32, draws: usize| -> Vec<i32> {
            let (mut current, target) = (from << 16, to << 16);
            (0..draws)
                .map(|_| {
                    current += (target - current) >> 1;
                    (current >> 16).min(h - 1) + 1
                })
                .collect()
        };
        // Ours, called every `ticks` from `start` toward `lever`, drawn.
        let ours = |start: SpeedNeedle, lever: SpeedNeedle, ticks: &[i32]| -> Vec<i32> {
            let mut ease = NeedleEase::default();
            let _ = ease.advance(start, 0);
            let _ = ease.advance(start, 1_000);
            ticks
                .iter()
                .map(|&t| speed_needle(ease.advance(lever, 1_000 + t), h).1)
                .collect()
        };
        let closed = SpeedNeedle::settled(0.0, false);
        let full = SpeedNeedle::settled(1.0, false);
        let half = SpeedNeedle::settled(0.5, false);
        // At the original's 2.5 ticks a draw (5 ticks every two draws: the
        // even draws land on whole ticks), its rows exactly.
        let every_two = |n: usize| (1..=n as i32).map(|k| k * 5).collect::<Vec<_>>();
        let up = original(0, 102, 8);
        assert_eq!(up, [52, 77, 90, 96, 99, 101, 102, 102]);
        let ours_up = ours(closed, full, &every_two(4));
        assert_eq!(ours_up, [up[1], up[3], up[5], up[7]], "closed to full");
        let down = original(101, 51, 8);
        assert_eq!(down, [77, 64, 58, 55, 53, 52, 52, 52]);
        assert_eq!(
            ours(full, half, &every_two(4)),
            [down[1], down[3], down[5], down[7]],
            "full to half"
        );
        // How long, a call a tick and at 60 Hz: the tick it reaches the
        // settled rows and stays.
        let settles = |start, lever, step: f32| {
            let ticks: Vec<i32> = (1..=60).map(|k| (k as f32 * step).round() as i32).collect();
            let rows = ours(start, lever, &ticks);
            let last = *rows.last().unwrap();
            let first = rows.iter().rposition(|&r| r != last).map_or(0, |i| i + 1);
            (ticks[first], last)
        };
        assert_eq!(settles(closed, full, 1.0), (17, 102), "closed to full");
        assert_eq!(settles(full, half, 1.0), (15, 52), "full to half");
        let frame = 182.02 / 60.0;
        assert_eq!(settles(closed, full, frame), (18, 102), "six frames");
        assert_eq!(settles(full, half, frame), (15, 52), "five frames");
        // Risen from closed to half it stops a row short, as the original's.
        assert_eq!(settles(closed, half, 1.0).1, original(0, 51, 30)[29]);
        assert_eq!(original(0, 51, 30)[29], 51);
        // And the drive ramp it read until round fifteen took 1.2 s.
        // Called twice on a tick, it eases once; a tick back restarts.
        let mut ease = NeedleEase::default();
        let first = ease.advance(full, 3);
        assert_eq!(ease.advance(full, 3), first);
        assert!(
            ease.advance(full, 1).eased == first.eased,
            "no ease back in time"
        );
        assert!(ease.advance(full, 2).eased > first.eased);
    }

    /// **The reverse key eases the needle through the zero**: down from a
    /// full lever to its reverse half, nothing drawn while the eased length
    /// is still above the zero, then growing below it to the floor.
    #[test]
    fn the_needle_eases_into_reverse_through_its_zero() {
        let h = 102;
        let mut ease = NeedleEase::default();
        let _ = ease.advance(SpeedNeedle::settled(1.0, false), 0);
        let _ = ease.advance(SpeedNeedle::settled(1.0, false), 1_000);
        let backing = SpeedNeedle::settled(1.0, true);
        let lengths: Vec<i32> = (1..=40)
            .map(|t| speed_needle(ease.advance(backing, 1_000 + t), h).1)
            .collect();
        let shown = lengths.iter().position(|&l| l > 0).unwrap();
        assert!(shown > 0, "a blank while it crosses: {lengths:?}");
        assert!(lengths[shown..].windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(*lengths.last().unwrap(), 52, "settled: the full reverse");
        // And back: the key let go, blank below the zero, then up to full.
        let ahead = SpeedNeedle::settled(1.0, false);
        let lengths: Vec<i32> = (41..=80)
            .map(|t| speed_needle(ease.advance(ahead, 1_000 + t), h).1)
            .collect();
        let shown = lengths.iter().position(|&l| l > 0).unwrap();
        assert!(shown > 0, "a blank while it crosses back: {lengths:?}");
        assert_eq!(*lengths.last().unwrap(), h, "settled: full");
    }

    #[test]
    fn a_full_throttle_fills_the_speed_gauge() {
        let art = art();
        let colours = colours();
        let space = Space::new(960, 600);
        let rect = element_rects(&art, space)[22];
        let gauge_w = ((rect.width as i64 * GAUGE_WIDTH) >> 16) as i32;
        let gauge_h = ((rect.height as i64 * GAUGE_HEIGHT) >> 16) as i32;
        let top = rect.y + rect.height - (gauge_h + gauge_h / 2) - 3;
        let bottom = rect.y + rect.height - 1;
        let zero_y = rect.y + rect.height - gauge_h / 2 - 2;
        let column = rect.x + rect.width - gauge_w - 1 + 1 + (gauge_w - 1) / 2;
        // The rows of the middle column in `colour`, inside the box. The
        // drive ramp's throttle is a limping Mech's, two fifths of the lever
        // (`HudState::throttle`): the gauge reads the lever.
        let needle = |lever: f32, reverse: bool, speed_kph: i32, colour: u8| {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([0, 0, 0, 255]);
            let state = HudState {
                throttle: lever * 0.4,
                speed_needle: SpeedNeedle::settled(lever, reverse),
                reverse,
                speed_kph,
                ..HudState::default()
            };
            draw(
                &mut frame,
                &state,
                &HudArtRef {
                    art: &art,
                    colours: &colours,
                    scale: None,
                },
            );
            let rows: Vec<i32> = (top + 1..bottom)
                .filter(|&y| {
                    let pixel = frame.colour[(y as u32 * frame.width + column as u32) as usize];
                    [pixel[0], pixel[1], pixel[2]] == colours[colour as usize]
                })
                .collect();
            rows
        };
        let span = |rows: &[i32]| (rows[0], rows[rows.len() - 1], rows.len() as i32);

        // Full forward: from the zero row up to the row under the box's top
        // line, whatever the speed reads.
        for speed in [0, 62, 200] {
            let rows = needle(1.0, false, speed, BAND);
            assert!(!rows.is_empty(), "no needle at full throttle, {speed} kph");
            assert_eq!(
                span(&rows),
                (top + 1, zero_y, zero_y - top),
                "a full throttle fills the box above its zero ({speed} kph)"
            );
        }
        // Half forward: the height's half, truncated, and the original's one
        // more row.
        let rows = needle(0.5, false, 62, BAND);
        let half = gauge_h / 2 + 1;
        assert_eq!(span(&rows), (zero_y - half, zero_y, half + 1), "half");
        // Standing, throttle closed: the tick, whatever the speed reads.
        let rows = needle(0.0, false, 62, BAND);
        assert_eq!(span(&rows), (zero_y - 1, zero_y, 2), "the standing tick");
        // Full reverse: halved, down to the row over the box's floor, in 7.
        let rows = needle(1.0, true, -31, BAR_EMPTY);
        assert_eq!(
            span(&rows),
            (zero_y - 1, bottom - 1, bottom - zero_y + 1),
            "a full reverse fills the box below its zero"
        );
    }

    /// The radar's rim is a circle inscribed in the pane's width
    /// (`[descriptor+0x7C]`, `0x1004BB40`), drawn in the colour table's
    /// entry 12; the blips are gated on being **inside that circle**
    /// (`0x1004BC7A` through `[descriptor+0x80]`), not inside the
    /// rectangle, so a contact in the pane's corner is not drawn; and
    /// the range readout writes half the range beside it
    /// (`0x10050909`). The owner's 2026-09-06 flight found all three
    /// missing.
    #[test]
    fn the_radar_has_a_rim_a_range_and_blips_only_inside_it() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(960, 600);
        let rect = radar_rect(space, 1).expect("mode 1 has a pane");
        let radius = rect.width / 2 - 1;
        let aspect = pixel_aspect(space);
        let per_unit = rect.width as f32 / 200_000.0;

        let frame_with = |contact: Option<Contact>, range: f32| {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([0, 0, 0, 255]);
            let mut state = HudState {
                radar_pane_rendered: true,
                radar_range: range,
                ..HudState::default()
            };
            state.contacts[0] = contact;
            draw(&mut frame, &state, &reference);
            frame
        };
        let count = |frame: &Framebuffer, colour: [u8; 3]| {
            let mut n = 0;
            for y in rect.y..rect.y + rect.height {
                for x in rect.x..rect.x + rect.width {
                    let pixel = frame.colour[(y as u32 * frame.width + x as u32) as usize];
                    if [pixel[0], pixel[1], pixel[2]] == colour {
                        n += 1;
                    }
                }
            }
            n
        };

        // The rim: painted in 2, and reaching the pane's sides but not
        // past them.
        let bare = frame_with(None, 200_000.0);
        assert!(count(&bare, colours[2]) > radius, "the rim is drawn");
        let mut left = i32::MAX;
        let mut right = i32::MIN;
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                let pixel = bare.colour[(y as u32 * bare.width + x as u32) as usize];
                if [pixel[0], pixel[1], pixel[2]] == colours[2] {
                    left = left.min(x);
                    right = right.max(x);
                }
            }
        }
        let centre_x = rect.x + rect.width / 2;
        assert_eq!(
            (centre_x - left, right - centre_x),
            (radius, radius),
            "the rim is inscribed in the pane's width"
        );

        // A hostile inside the circle draws its blip; the same hostile
        // out in the pane's corner — inside the rectangle, outside the
        // circle — draws nothing.
        let hostile = |east: f32, north: f32| {
            Some(Contact {
                east,
                north,
                relation: Relation::Enemy,
                is_target: false,
                kind: TargetKind::Actor,
                facing_degrees: None,
                id: 0,
            })
        };
        let blip = colours[usize::from(RGPE) % 16 + 1];
        let near = frame_with(hostile(0.5 * radius as f32 / per_unit, 0.0), 200_000.0);
        assert!(count(&near, blip) > 0, "a contact inside the rim is drawn");
        let corner = 0.8 * radius as f32 / per_unit;
        let out = frame_with(hostile(corner, -corner * aspect), 200_000.0);
        assert_eq!(
            count(&out, blip),
            0,
            "a contact in the pane's corner is outside the rim and is not drawn"
        );

        // The readout is half the range, so halving the range changes it.
        let halved = frame_with(None, 100_000.0);
        let differing = bare
            .colour
            .iter()
            .zip(&halved.colour)
            .filter(|(a, b)| a != b)
            .count();
        assert!(differing > 0, "the range readout follows the range");
    }

    /// **The radar's nav points** (`0x100504B4`, then the target draw's
    /// marker arm in `0x10050131`), from the descriptor's table at
    /// `0x1009E310`: every nav point inside the rim in entry 12, `RTGTNP`,
    /// or entry 13, `RRTGTNP`, once reached, and none past the rim; the held
    /// one drawn over it in entry 15, `RNP`, or 16, `RRNP`, and past the rim
    /// in entry 18, `RTGTOFF`, clamped onto it. The map draws them too: the
    /// marker loop runs before the overlay's mode test.
    #[test]
    fn the_radar_draws_the_nav_points_and_the_held_one_in_their_shapes() {
        use crate::hud::RadarNav;
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(960, 600);
        let rect = radar_rect(space, 1).expect("mode 1 has a pane");
        let radius = rect.width / 2 - 1;
        let aspect = pixel_aspect(space);
        let per_unit = rect.width as f32 / 200_000.0;
        let centre = (rect.x + rect.width / 2, rect.y + rect.height / 2);
        let shape_colour = |id: u16| colours[usize::from(id) % 16 + 1];
        let pixel = |frame: &Framebuffer, (x, y): (i32, i32)| {
            let p = frame.colour[(y as u32 * frame.width + x as u32) as usize];
            [p[0], p[1], p[2]]
        };
        let frame_with = |mode: u8, nav: Option<RadarNav>, held: Option<RadarNav>| {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([0, 0, 0, 255]);
            let mut state = HudState {
                radar_pane_rendered: true,
                radar_mode: mode,
                radar_range: radar_range(mode),
                ..HudState::default()
            };
            state.radar_nav_points[0] = nav;
            state.radar_nav_target = held;
            draw(&mut frame, &state, &reference);
            frame
        };
        let ahead = |north: f32, reached: bool| RadarNav {
            east: 0.0,
            north,
            reached,
        };

        // Half way to the rim, straight ahead.
        let near = 0.5 * radius as f32 / per_unit;
        let at = (centre.0, centre.1 - (near * per_unit) as i32);
        let free = frame_with(1, Some(ahead(near, false)), None);
        assert_eq!(pixel(&free, at), shape_colour(RTGTNP), "a nav point");
        let reached = frame_with(1, Some(ahead(near, true)), None);
        assert_eq!(pixel(&reached, at), shape_colour(RRTGTNP), "reached");
        let held = frame_with(1, Some(ahead(near, false)), Some(ahead(near, false)));
        assert_eq!(pixel(&held, at), shape_colour(RNP), "the held one");
        let held_reached = frame_with(1, Some(ahead(near, true)), Some(ahead(near, true)));
        assert_eq!(
            pixel(&held_reached, at),
            shape_colour(RRNP),
            "held, reached"
        );

        // Twice the rim's reach: the nav point is not drawn at all, and the
        // held one is marked on the rim along its bearing.
        let far = 2.0 * radius as f32 / per_unit;
        let blank = frame_with(1, None, None);
        let past = frame_with(1, Some(ahead(far, false)), None);
        assert_eq!(past.colour, blank.colour, "a nav point past the rim");
        let held_past = frame_with(1, Some(ahead(far, false)), Some(ahead(far, false)));
        let dy = -(far * per_unit) as i32;
        let up = dy as f32 / aspect;
        let on_rim = (
            centre.0,
            centre.1 + (dy as f32 * (radius as f32 / up.abs())) as i32,
        );
        assert_eq!(
            pixel(&held_past, on_rim),
            shape_colour(RTGTOFF),
            "the held one past the rim"
        );

        // The map marks them as well, at its own range.
        let map = radar_rect(space, 4).expect("the map has a pane");
        let map_per_unit = map.width as f32 / radar_range(4);
        let near = 0.25 * map.height as f32 / map_per_unit;
        let at = (
            map.x + map.width / 2,
            map.y + map.height / 2 - (near * map_per_unit) as i32,
        );
        let on_map = frame_with(4, Some(ahead(near, false)), None);
        assert_eq!(pixel(&on_map, at), shape_colour(RTGTNP), "on the map");
    }

    #[test]
    fn a_dead_mech_draws_nothing() {
        let art = art();
        let colours = colours();
        let mut frame = Framebuffer::new(320, 200);
        frame.clear([0, 0, 0, 255]);
        let state = HudState {
            lifecycle: Lifecycle::Dead,
            reticle: Some((160, 100)),
            ..HudState::default()
        };
        draw(
            &mut frame,
            &state,
            &HudArtRef {
                art: &art,
                colours: &colours,
                scale: None,
            },
        );
        assert_eq!(painted(&frame, Rect::new(0, 0, 320, 200)), 0);
    }

    #[test]
    fn the_weapon_colour_follows_the_phase_and_group() {
        let mut weapon = WeaponState {
            phase: WeaponPhase::Ready,
            ..WeaponState::default()
        };
        assert_eq!(weapon_colour(&weapon), 14);
        weapon.group = 2;
        assert_eq!(weapon_colour(&weapon), 3);
        weapon.phase = WeaponPhase::Recycling;
        assert_eq!(weapon_colour(&weapon), 11);
        weapon.phase = WeaponPhase::Absent;
        assert_eq!(weapon_colour(&weapon), 8);
    }

    /// A section at a given damage level, for the colour tests. The level
    /// itself is `mercs_sim::damage::damage_appearance_level`'s and is
    /// tested there; what these assert is the banding over it.
    fn hurt(level: u8) -> SectionState {
        SectionState {
            armour: 1.0 - f32::from(level) / 15.0,
            internal: 1.0 - f32::from(level) / 15.0,
            front_armour: 1.0,
            front_built: 1.0,
            rear_armour: 0.0,
            rear_built: 0.0,
            destroyed: false,
            damage_level: level,
        }
    }

    /// **The wireframe's bands, and that destroyed is 0 rather than the
    /// bars' `0xF3`.** An untouched section is not repainted at all, which
    /// is what leaves the silhouette in its own ink.
    #[test]
    fn the_overlay_colour_bands_are_the_originals() {
        assert_eq!(section_level(&hurt(0)), 0);
        assert_eq!(section_level(&hurt(15)), 15);
        assert_eq!(overlay_colour(&hurt(0)), None);
        assert_eq!(overlay_colour(&hurt(15)), Some(BAR_HIGH));
        assert_eq!(overlay_colour(&hurt(6)), Some(BAR_LOW));
        assert_eq!(
            overlay_colour(&SectionState {
                destroyed: true,
                ..hurt(0)
            }),
            Some(0),
            "the wireframe's destroyed colour is 0, not the bars' 0xF3"
        );
        // The three bands, at their boundaries: the original tests `> 11`
        // and `> 0`, so 11 is still the low band and 12 is the high one.
        assert_eq!(overlay_colour(&hurt(11)), Some(BAR_LOW));
        assert_eq!(overlay_colour(&hurt(12)), Some(BAR_HIGH));
        // The target pane's bands are `>= 12` and `>= 1` over the same
        // number, with blue where the wireframe leaves its own ink.
        assert_eq!(target_shade_colour(&hurt(0)), 7);
        assert_eq!(target_shade_colour(&hurt(1)), BAR_LOW);
        assert_eq!(target_shade_colour(&hurt(12)), BAR_HIGH);
    }

    /// **The wireframe's overlays cover the figure, not a corner of it.**
    /// They are pixels of the base 320×200 wireframe and are rescaled by
    /// the drawn variant's size over the base's; reading them as
    /// percentages, which this client did, shrank every one of them by the
    /// ratio between 100 and the base figure's own width and crowded them
    /// into the top-left. With every section destroyed, the repaint must
    /// reach most of the way across and down the figure.
    #[test]
    fn the_wireframes_overlays_are_measured_in_the_base_figures_pixels() {
        let mut art = art();
        // A base figure a third of the drawn one, as the archive's three
        // variants are: the overlays are authored against the small one.
        art.wireframe_base = (16, 16);
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(960, 600);
        let rect = element_rects(&art, space)[2];
        let mut frame = Framebuffer::new(960, 600);
        frame.clear([0, 0, 0, 255]);
        let mut state = HudState {
            pane_modes: [1; crate::hud::PANE_COUNT],
            ..HudState::default()
        };
        state.sections = [SectionState {
            destroyed: true,
            ..SectionState::default()
        }; SECTIONS];
        draw(&mut frame, &state, &reference);

        // The destroyed colour is 0, which the frame is cleared to, so the
        // repaint is measured as the *absence* of the silhouette's own ink
        // where the overlays reach. Measure instead against an undamaged
        // Mech: the pixels that changed are the overlays.
        let mut intact = Framebuffer::new(960, 600);
        intact.clear([0, 0, 0, 255]);
        let mut healthy = state;
        healthy.sections = [SectionState::default(); SECTIONS];
        draw(&mut intact, &healthy, &reference);
        let (mut min_x, mut max_x) = (i32::MAX, i32::MIN);
        let (mut min_y, mut max_y) = (i32::MAX, i32::MIN);
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                let at = (y as u32 * frame.width + x as u32) as usize;
                if frame.colour[at] != intact.colour[at] {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        assert!(min_x <= max_x, "the overlays repainted nothing");
        let shape = art.wireframe().expect("the test art has a wireframe");
        let (w, h) = (shape.width(), shape.height());
        assert!(
            max_x - min_x >= w / 2 && max_y - min_y >= h / 2,
            "the overlays reach across the figure: {} by {} of {w} by {h}",
            max_x - min_x,
            max_y - min_y
        );
    }

    /// **The HTAL bars are on one scale and the torsos carry two.** A
    /// section built with more armour draws a taller bar than one built
    /// with less, both at full, which is the thing eight equal columns
    /// cannot say; and the three torsos put their rear armour beside the
    /// front.
    #[test]
    fn the_htal_bars_share_one_scale_and_the_torsos_show_their_rear() {
        let art = art();
        let colours = colours();
        let reference = HudArtRef {
            art: &art,
            colours: &colours,
            scale: None,
        };
        let space = Space::new(960, 600);
        let rect = element_rects(&art, space)[2];
        let bars = |sections: [SectionState; SECTIONS]| {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([0, 0, 0, 255]);
            let mut state = HudState {
                pane_modes: [2; crate::hud::PANE_COUNT],
                ..HudState::default()
            };
            state.sections = sections;
            draw(&mut frame, &state, &reference);
            // The height of the green run in each column of the pane.
            let mut columns = vec![0usize; rect.width.max(0) as usize];
            for (column, count) in columns.iter_mut().enumerate() {
                for y in rect.y..rect.y + rect.height {
                    let x = rect.x + column as i32;
                    let pixel = frame.colour[(y as u32 * frame.width + x as u32) as usize];
                    if [pixel[0], pixel[1], pixel[2]] == colours[usize::from(BAND)] {
                        *count += 1;
                    }
                }
            }
            columns
        };

        // One heavy section and one light one, both at full armour: the
        // heavy one's bar must be the taller.
        let mut sections = [SectionState::default(); SECTIONS];
        for section in &mut sections {
            section.front_armour = 10.0;
            section.front_built = 10.0;
        }
        sections[2].front_armour = 40.0;
        sections[2].front_built = 40.0;
        let heights = bars(sections);
        let tallest = *heights.iter().max().expect("a pane of some width");
        let light = *heights
            .iter()
            .filter(|h| **h > 0 && **h < tallest)
            .max()
            .expect("a shorter bar as well");
        assert!(
            tallest >= light * 3,
            "the heaviest section's bar towers over the rest: {tallest} against {light}"
        );

        // A torso with rear armour paints more columns than one without.
        let mut without = sections;
        without[1].rear_built = 0.0;
        without[1].rear_armour = 0.0;
        let mut with = sections;
        with[1].rear_built = 10.0;
        with[1].rear_armour = 10.0;
        let painted = |columns: Vec<usize>| columns.iter().filter(|h| **h > 0).count();
        assert!(
            painted(bars(with)) > painted(bars(without)),
            "the torso's rear armour stands beside its front"
        );
    }

    /// **The label warns on the latch, not on the shutdown** (`0x100699AF`):
    /// `Heat` in the ordinary colour, then `Shutdown...` the moment the heat
    /// passes the overheat threshold — six seconds before the Mech goes — and
    /// `Overridden` once the pilot has answered it.
    #[test]
    fn the_heat_label_warns_on_the_latch_and_names_an_override() {
        use crate::hud::HeatWarning;

        assert_eq!(heat_label(&HudState::default()), ("Heat", TEXT_DEFAULT));
        assert_eq!(
            heat_label(&HudState {
                heat_warning: HeatWarning::Imminent,
                ..HudState::default()
            }),
            ("Shutdown...", BAR_HIGH)
        );
        assert_eq!(
            heat_label(&HudState {
                heat_warning: HeatWarning::Overridden,
                ..HudState::default()
            }),
            ("Overridden", BAR_HIGH)
        );
    }

    #[test]
    fn a_blip_is_chosen_by_kind_target_and_relation() {
        let mut contact = Contact {
            east: 0.0,
            north: 0.0,
            relation: Relation::Enemy,
            is_target: false,
            kind: TargetKind::Actor,
            facing_degrees: None,
            id: 0,
        };
        assert_eq!(blip_shape(&contact, true), Some(RGPE));
        contact.is_target = true;
        assert_eq!(blip_shape(&contact, true), Some(RTGTGTE));
        assert_eq!(blip_shape(&contact, false), Some(RTGTOFE));
        contact.is_target = false;
        assert_eq!(blip_shape(&contact, false), None);
        contact.kind = TargetKind::NavPoint;
        assert_eq!(blip_shape(&contact, true), Some(RTGTNP));
        contact.is_target = true;
        assert_eq!(blip_shape(&contact, true), Some(RNP));
    }
}
