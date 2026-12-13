//! **Where the HUD draws**: the primitives [`crate::hud_original`] reduces to,
//! behind a trait, so the same recovered HUD can be drawn into a framebuffer on
//! the CPU or recorded for the GPU. `docs/PLAN_GPU_HUD.md` §3–4.
//!
//! Everything the HUD puts on the frame is one of three things:
//!
//! - **a span**: a solid rectangle of one palette index. Fills, outlines, bars
//!   and every line, which [`crate::hud_original`]'s pen walks on the CPU and
//!   hands over as horizontal runs;
//! - **a shape**: archive art sampled into a destination rectangle, either
//!   magnified about an origin by [`sample`]'s rule or stretched to fill it,
//!   in the art's own indices or a single tint where the art has ink;
//! - **a glyph**: one character of the archive font, magnified the same way,
//!   in one index.
//!
//! Each takes an optional clip, the element surface the original confines a
//! draw to, and the frame itself clips everything. Colours are **palette
//! indices**, not RGB. The canvas owns the table, so a device can resolve them
//! wherever it composes. Every HUD colour is opaque, so later draws overwrite
//! earlier ones and order is the only blending there is.
//!
//! [`FramebufferCanvas`] is the CPU backend: exactly the pixels the pen wrote
//! when it drew through [`crate::overlay::Overlay`] directly, which
//! `crates/mercs-app/tests/integration/hud_parity.rs` holds it to.

use mercs_assets::hud_art::{HudFont, Shape};

use crate::overlay::Rect;
use crate::raster::Framebuffer;

/// Which art texel a magnified pixel shows: nearest, from the centre of the
/// destination pixel, clamped inside the source.
///
/// `drawn` is the pixel's offset from the art's origin in frame pixels. **The
/// one sampling rule**, shared by every backend: a device that reimplements it
/// must repeat this arithmetic exactly, float to integer truncation included.
#[must_use]
pub fn sample(drawn: i32, scale: f32, source_length: i32) -> i32 {
    let at = ((drawn as f32 + 0.5) / scale) as i32;
    at.clamp(0, source_length - 1)
}

/// How a shape's texels map onto its destination rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// Magnified by `scale` about `origin`, the frame pixel the art's own
    /// `(0, 0)` lands on, with [`sample`]. The destination need not be the
    /// shape's magnified bounds: the damage wireframe's overlays sample the
    /// figure over rectangles of their own, and clamp at its edge.
    Magnified { origin: (i32, i32), scale: f32 },
    /// Stretched so the whole shape fills the destination, each axis on its
    /// own in integer arithmetic (`offset * source / destination`).
    Stretched,
}

/// A surface the HUD draws into. See the module documentation.
pub trait HudCanvas {
    /// A solid rectangle of `index`.
    fn span(&mut self, rect: Rect, index: u8, clip: Option<Rect>);
    /// `shape` sampled into `dest`. Where the art has a texel, it is drawn in
    /// the art's own index, or in `tint` when one is given; where it has none,
    /// nothing is drawn.
    fn shape(
        &mut self,
        shape: &Shape,
        dest: Rect,
        placement: Placement,
        tint: Option<u8>,
        clip: Option<Rect>,
    );
    /// The glyph for `byte` magnified by `scale` into `dest`, whose origin is
    /// its top-left and whose size the caller has already magnified, in
    /// `index` where it has ink.
    fn glyph(
        &mut self,
        font: &HudFont,
        byte: u8,
        dest: Rect,
        scale: f32,
        index: u8,
        clip: Option<Rect>,
    );
}

/// The CPU backend: the HUD drawn into a framebuffer in the colours of a
/// 256-entry table.
///
/// **It writes texels rather than blending them.** Every colour it draws is
/// opaque, and [`crate::overlay::Overlay::blend`] at full alpha is an
/// assignment, so the result is the same, and a span can fill a clipped row as
/// one slice.
pub struct FramebufferCanvas<'a> {
    target: &'a mut Framebuffer,
    colours: &'a [[u8; 3]; 256],
    /// Each destination column's source column for the draw in progress,
    /// kept between draws so a HUD frame allocates once.
    columns: Vec<i32>,
}

impl<'a> FramebufferCanvas<'a> {
    pub fn new(target: &'a mut Framebuffer, colours: &'a [[u8; 3]; 256]) -> Self {
        Self {
            target,
            colours,
            columns: Vec::new(),
        }
    }

    fn rgba(&self, index: u8) -> [u8; 4] {
        let [r, g, b] = self.colours[usize::from(index)];
        [r, g, b, 255]
    }

    /// One texel through the clip and the frame.
    fn plot(&mut self, x: i32, y: i32, rgba: [u8; 4], clip: Option<Rect>) {
        if let Some(clip) = clip
            && (x < clip.x || y < clip.y || x >= clip.x + clip.width || y >= clip.y + clip.height)
        {
            return;
        }
        if x < 0 || y < 0 || x >= self.target.width as i32 || y >= self.target.height as i32 {
            return;
        }
        let index = (y as usize) * (self.target.width as usize) + (x as usize);
        self.target.colour[index] = rgba;
    }
}

impl HudCanvas for FramebufferCanvas<'_> {
    fn span(&mut self, rect: Rect, index: u8, clip: Option<Rect>) {
        let rgba = self.rgba(index);
        // The rectangle, the clip and the frame intersected, in i64 so an
        // extent near the i32 limit cannot wrap.
        let mut left = i64::from(rect.x);
        let mut top = i64::from(rect.y);
        let mut right = left + i64::from(rect.width.max(0));
        let mut bottom = top + i64::from(rect.height.max(0));
        if let Some(clip) = clip {
            left = left.max(i64::from(clip.x));
            top = top.max(i64::from(clip.y));
            right = right.min(i64::from(clip.x) + i64::from(clip.width));
            bottom = bottom.min(i64::from(clip.y) + i64::from(clip.height));
        }
        let (width, height) = (i64::from(self.target.width), i64::from(self.target.height));
        let (left, top) = (left.max(0), top.max(0));
        let (right, bottom) = (right.min(width), bottom.min(height));
        if left >= right || top >= bottom {
            return;
        }
        let stride = self.target.width as usize;
        for row in top as usize..bottom as usize {
            let start = row * stride;
            self.target.colour[start + left as usize..start + right as usize].fill(rgba);
        }
    }

    fn shape(
        &mut self,
        shape: &Shape,
        dest: Rect,
        placement: Placement,
        tint: Option<u8>,
        clip: Option<Rect>,
    ) {
        let frame = &shape.frame;
        let (source_w, source_h) = (frame.width as i32, frame.height as i32);
        if source_w == 0 || source_h == 0 || dest.width <= 0 || dest.height <= 0 {
            return;
        }
        let stretched = |offset: i32, source: i32, drawn: i32| {
            ((i64::from(offset) * i64::from(source)) / i64::from(drawn)).min(i64::from(source) - 1)
                as i32
        };
        let mut columns = std::mem::take(&mut self.columns);
        columns.clear();
        columns.extend((0..dest.width).map(|column| match placement {
            Placement::Magnified { origin, scale } => {
                sample(dest.x + column - origin.0, scale, source_w)
            }
            Placement::Stretched => stretched(column, source_w, dest.width),
        }));
        for row in 0..dest.height {
            let source_row = match placement {
                Placement::Magnified { origin, scale } => {
                    sample(dest.y + row - origin.1, scale, source_h)
                }
                Placement::Stretched => stretched(row, source_h, dest.height),
            };
            for (column, &source_column) in columns.iter().enumerate() {
                if let Some(index) = frame.pixel(source_column as u32, source_row as u32) {
                    let rgba = self.rgba(tint.unwrap_or(index));
                    self.plot(dest.x + column as i32, dest.y + row, rgba, clip);
                }
            }
        }
        self.columns = columns;
    }

    fn glyph(
        &mut self,
        font: &HudFont,
        byte: u8,
        dest: Rect,
        scale: f32,
        index: u8,
        clip: Option<Rect>,
    ) {
        let Some((width, ink)) = font.glyphs.get(usize::from(byte)) else {
            return;
        };
        let width = *width as i32;
        let height = font.height as i32;
        let rgba = self.rgba(index);
        let mut columns = std::mem::take(&mut self.columns);
        columns.clear();
        columns.extend((0..dest.width).map(|column| sample(column, scale, width)));
        for row in 0..dest.height {
            let source_row = sample(row, scale, height);
            for (column, &source_column) in columns.iter().enumerate() {
                if ink[(source_row * width + source_column) as usize] {
                    self.plot(dest.x + column as i32, dest.y + row, rgba, clip);
                }
            }
        }
        self.columns = columns;
    }
}

/// Points of a line gathered into horizontal runs, each handed to a canvas as
/// a one-pixel-high span.
///
/// A line's pixels are the same whether written one at a time or as the runs
/// they form, because every HUD colour is opaque. Runs are what a device
/// wants: a horizontal line is one span rather than hundreds.
#[derive(Debug, Default)]
pub struct Runs {
    run: Option<(i32, i32, i32)>,
}

impl Runs {
    /// Add a point, emitting the run it cannot extend.
    pub fn push(
        &mut self,
        canvas: &mut dyn HudCanvas,
        x: i32,
        y: i32,
        index: u8,
        clip: Option<Rect>,
    ) {
        if let Some((row, left, right)) = &mut self.run
            && *row == y
            && x >= *left - 1
            && x <= *right + 1
        {
            *left = (*left).min(x);
            *right = (*right).max(x);
            return;
        }
        self.finish(canvas, index, clip);
        self.run = Some((y, x, x));
    }

    /// Emit the run in progress.
    pub fn finish(&mut self, canvas: &mut dyn HudCanvas, index: u8, clip: Option<Rect>) {
        if let Some((row, left, right)) = self.run.take() {
            canvas.span(Rect::new(left, row, right - left + 1, 1), index, clip);
        }
    }
}
