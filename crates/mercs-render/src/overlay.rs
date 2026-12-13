//! A small 2D path for drawing over a finished frame.
//!
//! The triangle rasteriser cannot draw a HUD: it projects, it depth-tests, and
//! everything it draws is in world space. A HUD is none of those things. This
//! is the smallest path that covers what one needs — filled and outlined
//! rectangles, lines, and text.
//!
//! **It writes colour and never depth.** That keeps
//! [`Framebuffer::covered_fraction`] a measurement of the geometry, which is
//! what the render tests use it as; a HUD contributing to it would make a frame
//! that drew no world at all look like a frame that drew one.
//!
//! **The font is this crate's own, not the archive's.** `FONT` resources are
//! decoded in `mercs-formats`, and binding them is worth doing when the HUD
//! stops being a minimum one. A 3×5 glyph set is here so that a label needs no
//! asset resolution at all, and nothing about it is a claim about the original.
//!
//! [`Framebuffer::covered_fraction`]: crate::raster::Framebuffer::covered_fraction

use crate::raster::Framebuffer;

/// An axis-aligned rectangle in pixels, from its top-left corner.
///
/// Signed, because a caller laying a HUD out from the right or bottom edge
/// produces negative intermediates, and clamping them at the type would hide an
/// arithmetic error rather than clip it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    #[must_use]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub fn inset(self, by: i32) -> Self {
        Self {
            x: self.x + by,
            y: self.y + by,
            width: self.width - by * 2,
            height: self.height - by * 2,
        }
    }
}

/// Draws over a framebuffer's colour buffer.
pub struct Overlay<'a> {
    target: &'a mut Framebuffer,
}

impl<'a> Overlay<'a> {
    pub fn new(target: &'a mut Framebuffer) -> Self {
        Self { target }
    }

    /// Source-over blend of one texel.
    ///
    /// Out of bounds is a no-op rather than a panic: a HUD laid out for one
    /// frame size and drawn into another should lose its edges, not stop the
    /// frame.
    ///
    /// **The alpha composes too.** Over an opaque frame the result is what
    /// it always was, to the byte: the coverage comes out at 255 exactly.
    /// Over a transparent layer — a frame cleared to alpha zero — the texel
    /// records its coverage and its colour premultiplied by it, which is
    /// what a device composites the layer with once, after the frame
    /// boundary. See `Device::overlay`.
    pub fn blend(&mut self, x: i32, y: i32, colour: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.target.width as i32 || y >= self.target.height as i32 {
            return;
        }
        let index = (y as usize) * (self.target.width as usize) + (x as usize);
        let alpha = colour[3] as u32;
        if alpha == 0 {
            return;
        }
        if alpha == 255 {
            self.target.colour[index] = colour;
            return;
        }
        let destination = self.target.colour[index];
        let keep = 255 - alpha;
        let mix =
            |source: u8, under: u8| (((source as u32 * alpha) + (under as u32 * keep)) / 255) as u8;
        let coverage = (alpha + (u32::from(destination[3]) * keep) / 255) as u8;
        self.target.colour[index] = [
            mix(colour[0], destination[0]),
            mix(colour[1], destination[1]),
            mix(colour[2], destination[2]),
            coverage,
        ];
    }

    pub fn fill_rect(&mut self, rect: Rect, colour: [u8; 4]) {
        for y in rect.y..rect.y.saturating_add(rect.height.max(0)) {
            for x in rect.x..rect.x.saturating_add(rect.width.max(0)) {
                self.blend(x, y, colour);
            }
        }
    }

    /// A one-pixel outline drawn inside the rectangle's bounds.
    pub fn stroke_rect(&mut self, rect: Rect, colour: [u8; 4]) {
        if rect.width <= 0 || rect.height <= 0 {
            return;
        }
        let right = rect.x + rect.width - 1;
        let bottom = rect.y + rect.height - 1;
        for x in rect.x..=right {
            self.blend(x, rect.y, colour);
            self.blend(x, bottom, colour);
        }
        for y in rect.y..=bottom {
            self.blend(rect.x, y, colour);
            self.blend(right, y, colour);
        }
    }

    /// Bresenham, so a line is the same set of texels drawn from either end.
    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), colour: [u8; 4]) {
        bresenham(from, to, |x, y| self.blend(x, y, colour));
    }

    /// Draw `text` with its top-left at `(x, y)`, each glyph texel `scale`
    /// pixels square. Returns the width drawn, so a caller can lay out a run.
    ///
    /// Unknown characters draw nothing but still advance, so a label with a
    /// stray character stays aligned with the ones around it.
    pub fn text(&mut self, x: i32, y: i32, scale: i32, text: &str, colour: [u8; 4]) -> i32 {
        let scale = scale.max(1);
        let advance = (GLYPH_WIDTH as i32 + 1) * scale;
        let mut pen = x;
        for character in text.chars() {
            if let Some(glyph) = glyph(character) {
                for (row, bits) in glyph.iter().enumerate() {
                    for column in 0..GLYPH_WIDTH {
                        // The leftmost column is the high bit of the three, so
                        // the literals below read the way the glyph looks.
                        if bits & (1 << (GLYPH_WIDTH - 1 - column)) != 0 {
                            self.fill_rect(
                                Rect::new(
                                    pen + column as i32 * scale,
                                    y + row as i32 * scale,
                                    scale,
                                    scale,
                                ),
                                colour,
                            );
                        }
                    }
                }
            }
            pen += advance;
        }
        pen - x
    }

    /// Width [`text`] would draw, without drawing it.
    ///
    /// [`text`]: Overlay::text
    #[must_use]
    pub fn text_width(text: &str, scale: i32) -> i32 {
        let scale = scale.max(1);
        let count = text.chars().count() as i32;
        if count == 0 {
            0
        } else {
            count * (GLYPH_WIDTH as i32 + 1) * scale - scale
        }
    }
}

/// Texels across one glyph. Height is [`GLYPH_HEIGHT`].
pub const GLYPH_WIDTH: usize = 3;
/// Texels down one glyph.
pub const GLYPH_HEIGHT: usize = 5;

/// The 3×5 glyph for a character, top row first, or `None` if there is none.
///
/// Lower case folds to upper: the set has one case, and a caller that passes
/// mixed case should get letters rather than gaps.
#[must_use]
pub fn glyph(character: char) -> Option<[u8; GLYPH_HEIGHT]> {
    Some(match character.to_ascii_uppercase() {
        ' ' => [0b000, 0b000, 0b000, 0b000, 0b000],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b111, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b111, 0b100, 0b100, 0b100, 0b111],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b111, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b111, 0b100, 0b100],
        'G' => [0b111, 0b100, 0b101, 0b101, 0b111],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b111],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'Q' => [0b111, 0b101, 0b101, 0b111, 0b001],
        'R' => [0b111, 0b101, 0b111, 0b110, 0b101],
        'S' => [0b111, 0b100, 0b111, 0b001, 0b111],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        _ => return None,
    })
}

/// Every point of the line from `from` to `to`, both ends included, in order:
/// Bresenham, as [`Overlay::line`] draws it and as the HUD's pen walks it.
pub fn bresenham(from: (i32, i32), to: (i32, i32), mut point: impl FnMut(i32, i32)) {
    let (mut x, mut y) = from;
    let dx = (to.0 - x).abs();
    let dy = -(to.1 - y).abs();
    let step_x = if x < to.0 { 1 } else { -1 };
    let step_y = if y < to.1 { 1 } else { -1 };
    let mut error = dx + dy;
    loop {
        point(x, y);
        if x == to.0 && y == to.1 {
            return;
        }
        let doubled = error * 2;
        if doubled >= dy {
            error += dy;
            x += step_x;
        }
        if doubled <= dx {
            error += dx;
            y += step_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Framebuffer {
        let mut fb = Framebuffer::new(32, 32);
        fb.clear([0, 0, 0, 255]);
        fb
    }

    fn texel(fb: &Framebuffer, x: usize, y: usize) -> [u8; 4] {
        fb.colour[y * fb.width as usize + x]
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_frame_fills_and_clips_hold() {
        // drawing_over_a_frame_does_not_touch_its_depth
        // The overlay must leave depth alone, so `covered_fraction` stays a
        // measurement of the geometry. A HUD counting toward it would make a frame
        // that drew no world look like one that did.
        {
            let mut fb = frame();
            let before = fb.covered_fraction();
            Overlay::new(&mut fb).fill_rect(Rect::new(0, 0, 32, 32), [255, 0, 0, 255]);
            assert_eq!(
                fb.covered_fraction(),
                before,
                "drawing_over_a_frame_does_not_touch_its_depth"
            );
            assert_eq!(before, 0.0, "drawing_over_a_frame_does_not_touch_its_depth");
            assert_eq!(
                texel(&fb, 16, 16),
                [255, 0, 0, 255],
                "drawing_over_a_frame_does_not_touch_its_depth"
            );
        }
        // drawing_outside_the_frame_clips_rather_than_panicking
        // Out of bounds clips rather than panicking. A HUD laid out for one frame
        // size and drawn into another should lose its edges, not stop the frame.
        {
            let mut fb = frame();
            let mut overlay = Overlay::new(&mut fb);
            overlay.fill_rect(Rect::new(-10, -10, 15, 15), [255, 255, 255, 255]);
            overlay.fill_rect(Rect::new(28, 28, 20, 20), [255, 255, 255, 255]);
            overlay.line((-50, 16), (50, 16), [255, 255, 255, 255]);
            overlay.text(-20, -20, 2, "CLIPPED", [255, 255, 255, 255]);
            assert_eq!(
                texel(&fb, 4, 4),
                [255, 255, 255, 255],
                "drawing_outside_the_frame_clips_rather_than_panicking"
            );
            assert_eq!(
                texel(&fb, 5, 5),
                [0, 0, 0, 255],
                "drawing_outside_the_frame_clips_rather_than_panicking: the clip is exact"
            );
            assert_eq!(
                texel(&fb, 31, 31),
                [255, 255, 255, 255],
                "drawing_outside_the_frame_clips_rather_than_panicking"
            );
        }
        // a_half_transparent_fill_lands_halfway_between_the_two_colours
        {
            let mut fb = frame();
            Overlay::new(&mut fb).fill_rect(Rect::new(0, 0, 4, 4), [255, 255, 255, 128]);
            let blended = texel(&fb, 1, 1);
            assert!(
                (120..=136).contains(&blended[0]),
                "a_half_transparent_fill_lands_halfway_between_the_two_colours: half over black should be near mid grey, got {blended:?}"
            );
            assert_eq!(
                blended[3], 255,
                "a_half_transparent_fill_lands_halfway_between_the_two_colours: the frame stays opaque"
            );
        }
        // a_fully_transparent_draw_changes_nothing
        {
            let mut fb = frame();
            Overlay::new(&mut fb).fill_rect(Rect::new(0, 0, 32, 32), [255, 0, 0, 0]);
            assert_eq!(
                texel(&fb, 16, 16),
                [0, 0, 0, 255],
                "a_fully_transparent_draw_changes_nothing"
            );
        }
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_frame_shapes_hold() {
        // an_outline_sits_inside_the_rectangle_it_names
        // An outline is drawn **inside** the rectangle, so a bar and its frame at
        // the same coordinates line up rather than the frame sitting a pixel out.
        {
            let mut fb = frame();
            Overlay::new(&mut fb).stroke_rect(Rect::new(4, 4, 8, 8), [0, 255, 0, 255]);
            assert_eq!(
                texel(&fb, 4, 4),
                [0, 255, 0, 255],
                "an_outline_sits_inside_the_rectangle_it_names: top-left corner"
            );
            assert_eq!(
                texel(&fb, 11, 11),
                [0, 255, 0, 255],
                "an_outline_sits_inside_the_rectangle_it_names: bottom-right corner"
            );
            assert_eq!(
                texel(&fb, 12, 12),
                [0, 0, 0, 255],
                "an_outline_sits_inside_the_rectangle_it_names: nothing outside it"
            );
            assert_eq!(
                texel(&fb, 8, 8),
                [0, 0, 0, 255],
                "an_outline_sits_inside_the_rectangle_it_names: and it is hollow"
            );
        }
        // a_line_is_the_same_drawn_from_either_end
        // A line must be the same set of texels drawn from either end, or a HUD
        // redrawn with its endpoints swapped shimmers.
        {
            let render = |from, to| {
                let mut fb = frame();
                Overlay::new(&mut fb).line(from, to, [255, 255, 255, 255]);
                fb.colour
            };
            assert_eq!(
                render((2, 3), (29, 21)),
                render((29, 21), (2, 3)),
                "a_line_is_the_same_drawn_from_either_end"
            );
        }
        // a_glyph_is_not_drawn_mirrored
        // Glyphs are laid out with the leftmost column in the high bit, so the
        // literals read the way the glyph looks. `L` is the cheapest character to
        // catch a mirrored one: it is asymmetric and unmistakable.
        {
            let mut fb = frame();
            Overlay::new(&mut fb).text(1, 1, 1, "L", [255, 255, 255, 255]);
            // The upright stroke is on the left and the foot runs right.
            assert_eq!(
                texel(&fb, 1, 1),
                [255, 255, 255, 255],
                "a_glyph_is_not_drawn_mirrored: top of the stem"
            );
            assert_eq!(
                texel(&fb, 2, 1),
                [0, 0, 0, 255],
                "a_glyph_is_not_drawn_mirrored: and nothing beside it"
            );
            assert_eq!(
                texel(&fb, 3, 5),
                [255, 255, 255, 255],
                "a_glyph_is_not_drawn_mirrored: end of the foot"
            );
        }
    }

    #[test]
    fn text_reports_the_width_it_drew() {
        let mut fb = Framebuffer::new(256, 32);
        fb.clear([0, 0, 0, 255]);
        let drawn = Overlay::new(&mut fb).text(0, 0, 2, "HEAT", [255, 255, 255, 255]);
        // Four glyphs of three texels at scale two, with a one-texel gap
        // between them, and the trailing gap is not part of the width.
        assert_eq!(Overlay::text_width("HEAT", 2), 4 * 8 - 2);
        assert!(drawn >= Overlay::text_width("HEAT", 2));
        assert_eq!(Overlay::text_width("", 2), 0);
    }

    /// Case folds, so a caller passing mixed case gets letters rather than
    /// gaps, and an unknown character advances rather than collapsing the run.
    #[test]
    fn lower_case_folds_and_an_unknown_character_still_advances() {
        assert_eq!(glyph('a'), glyph('A'));
        assert!(glyph('@').is_none());
        let mut fb = Framebuffer::new(64, 16);
        fb.clear([0, 0, 0, 255]);
        let with_gap = Overlay::new(&mut fb).text(0, 0, 1, "A@A", [255, 255, 255, 255]);
        assert_eq!(with_gap, Overlay::text_width("A@A", 1) + 1);
    }

    /// Every glyph must fit the cell it declares, or text overlaps its
    /// neighbour by a column that only shows up at a small scale.
    #[test]
    fn no_glyph_overflows_its_declared_cell() {
        for character in " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ.:-%/".chars() {
            let rows = glyph(character).unwrap_or_else(|| panic!("{character} should exist"));
            for bits in rows {
                assert_eq!(
                    bits & !0b111,
                    0,
                    "{character} sets a bit outside its {GLYPH_WIDTH} columns"
                );
            }
        }
    }
}
