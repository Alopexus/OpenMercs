//! The screen as an indexed image: what a palette change does to a frame.
//!
//! The original renders to an eight-bit display and animates its palette. A
//! screen flash is not drawn onto the picture; the palette every pixel's index
//! resolves through is faded from one authored `PAL` to another and back, and
//! the picture recolours with it. See `docs/formats/palette.md`, *The
//! cross-fade*.
//!
//! This framebuffer holds colours, not indices, so the flash is applied after
//! the frame is drawn: each pixel is read back to the entry of the **base**
//! palette nearest to it — the palette the picture would have been composed
//! through — and written out as that entry of the palette on display. While the
//! display palette is the base palette the frame is left untouched, because
//! quantising a picture that was never indexed would only coarsen it.
//!
//! **The nearest-entry read-back is this project's, not the original's.** The
//! original never has to find an index for a colour; its pixels are indices.
//! It is the one place this reproduction reads the picture back, and it is
//! labelled as such.

use crate::raster::Framebuffer;

/// One widened palette: 256 entries of eight-bit red, green and blue.
pub type DisplayPalette = [[u8; 3]; 256];

/// Bits of each channel the read-back keys on. Five bits per channel is
/// 32,768 cells, one byte each, and one nearest-entry search per cell at
/// build time rather than per pixel per frame.
pub const READ_BACK_BITS: u32 = 5;

/// A base palette and the read-back table built over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteRemap {
    base: DisplayPalette,
    /// Nearest base entry for each 15-bit colour.
    nearest: Vec<u8>,
    /// The light view's smoothed read-back, where asked for
    /// ([`PaletteRemap::smoothed_toward`]).
    light: Option<Box<LightRamp>>,
}

/// **The light view's colour by luminance**: what a held palette (the light
/// amplification's, slot 12) makes of the base entries near each
/// luminance, as one smooth ramp.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LightRamp {
    toward: DisplayPalette,
    ramp: [[u8; 3]; 256],
}

/// How widely the ramp gathers the base entries round a luminance, in
/// levels of 255.
const LIGHT_RAMP_SPREAD: f64 = 6.0;

/// A colour's luminance, Rec. 709's weights over the stored bytes.
fn luminance(colour: [u8; 3]) -> f64 {
    0.2126 * f64::from(colour[0]) + 0.7152 * f64::from(colour[1]) + 0.0722 * f64::from(colour[2])
}

impl PaletteRemap {
    /// Build the read-back table for a base palette. Costs one nearest-entry
    /// search per 15-bit colour, once.
    #[must_use]
    pub fn new(base: DisplayPalette) -> Self {
        let cells = 1usize << (READ_BACK_BITS * 3);
        let mut nearest = Vec::with_capacity(cells);
        for cell in 0..cells {
            let colour = cell_colour(cell);
            let mut best = (u32::MAX, 0u8);
            for (index, entry) in base.iter().enumerate() {
                let distance = distance(colour, *entry);
                if distance < best.0 {
                    best = (distance, index as u8);
                }
            }
            nearest.push(best.1);
        }
        Self {
            base,
            nearest,
            light: None,
        }
    }

    /// **This read-back, smoothed for a held palette** (the owner's note on
    /// checklist 17: "Night time fog looks strange in thermal optics mode";
    /// `MERCS_THERMAL_READ=smooth`). The nearest-entry read-back recolours
    /// a true-colour picture by the palette entry each pixel lands nearest,
    /// and the light amplification's table is no function of brightness:
    /// neighbouring dark blues of a night sky land on entries it recolours
    /// fifty levels apart, so a soft gradient breaks into rings. Smoothed,
    /// a cell takes `toward`'s colours for the base entries of its
    /// luminance, gathered into one ramp, and is cross-faded from its own
    /// colour by how far the display has gone from the base toward
    /// `toward`, so the fade in and back starts and ends at the frame.
    #[must_use]
    pub fn smoothed_toward(mut self, toward: DisplayPalette) -> Self {
        let mut ramp = [[0u8; 3]; 256];
        for (level, out) in ramp.iter_mut().enumerate() {
            let mut sum = [0.0f64; 3];
            let mut weights = 0.0f64;
            for (entry, colour) in self.base.iter().zip(&toward) {
                let away = (luminance(*entry) - level as f64) / LIGHT_RAMP_SPREAD;
                let weight = (-0.5 * away * away).exp();
                weights += weight;
                for (s, c) in sum.iter_mut().zip(colour) {
                    *s += weight * f64::from(*c);
                }
            }
            if weights < 1e-30 {
                // Far from every entry: the entry nearest in luminance.
                let nearest = self
                    .base
                    .iter()
                    .enumerate()
                    .min_by(|a, b| {
                        let da = (luminance(*a.1) - level as f64).abs();
                        let db = (luminance(*b.1) - level as f64).abs();
                        da.total_cmp(&db)
                    })
                    .map_or(0, |(i, _)| i);
                *out = toward[nearest];
            } else {
                *out = sum.map(|s| (s / weights).round().clamp(0.0, 255.0) as u8);
            }
        }
        self.light = Some(Box::new(LightRamp { toward, ramp }));
        self
    }

    /// Whether this read-back is the light view's smoothed one.
    #[must_use]
    pub fn smoothed(&self) -> bool {
        self.light.is_some()
    }

    #[must_use]
    pub fn base(&self) -> &DisplayPalette {
        &self.base
    }

    /// The base entry a colour reads back to.
    #[must_use]
    pub fn index_of(&self, colour: [u8; 3]) -> u8 {
        self.nearest[cell_of(colour)]
    }

    /// Whether `display` recolours anything: a display equal to the base is
    /// the identity, and [`PaletteRemap::apply`] skips it.
    #[must_use]
    pub fn recolours(&self, display: &DisplayPalette) -> bool {
        *display != self.base
    }

    /// The display colour of every read-back cell, in cell order, alpha
    /// 255: `display[nearest[cell]]`. What a device that keys each pixel to
    /// its cell and looks the colour up needs — one table of
    /// `1 << (READ_BACK_BITS * 3)` entries, rebuilt per display palette.
    /// The cell of a colour is [`PaletteRemap::cell_of`], which the device
    /// must compute the same way.
    #[must_use]
    pub fn composed(&self, display: &DisplayPalette) -> Vec<[u8; 4]> {
        if let Some(light) = &self.light {
            return self.composed_smooth(display, light);
        }
        self.nearest
            .iter()
            .map(|index| {
                let entry = display[usize::from(*index)];
                [entry[0], entry[1], entry[2], 255]
            })
            .collect()
    }

    /// The smoothed read-back's table ([`PaletteRemap::smoothed_toward`]):
    /// each cell's own colour, cross-faded to the ramp's colour at its
    /// luminance by how far `display` has gone from the base toward the
    /// held palette (its projection on that line, clamped to 0..1).
    fn composed_smooth(&self, display: &DisplayPalette, light: &LightRamp) -> Vec<[u8; 4]> {
        let (mut along, mut whole) = (0.0f64, 0.0f64);
        for ((base, shown), toward) in self.base.iter().zip(display).zip(&light.toward) {
            for i in 0..3 {
                let way = f64::from(toward[i]) - f64::from(base[i]);
                along += way * (f64::from(shown[i]) - f64::from(base[i]));
                whole += way * way;
            }
        }
        let along = if whole > 0.0 {
            (along / whole).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (0..1usize << (READ_BACK_BITS * 3))
            .map(|cell| {
                let own = cell_colour(cell);
                let ramp = light.ramp[luminance(own).round().clamp(0.0, 255.0) as usize];
                let mix = |i: usize| {
                    ((1.0 - along) * f64::from(own[i]) + along * f64::from(ramp[i]))
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                // A clear alpha marks the table as smooth, for the device to
                // read between its cells (the tail's and the glass's
                // `between_cells`).
                [mix(0), mix(1), mix(2), 0]
            })
            .collect()
    }

    /// The read-back cell a colour keys to: the top [`READ_BACK_BITS`] of
    /// red, then green, then blue.
    #[must_use]
    pub fn cell_of(colour: [u8; 3]) -> usize {
        cell_of(colour)
    }

    /// Recolour the frame through `display`, as the original's display would
    /// show a frame composed through the base palette. A display equal to
    /// the base is the identity and is skipped, so a picture that was never
    /// indexed is not coarsened for nothing; [`PaletteRemap::quantise`] is
    /// the same pass with the skip removed.
    pub fn apply(&self, target: &mut Framebuffer, display: &DisplayPalette) {
        if *display == self.base {
            return;
        }
        self.quantise(target, display);
    }

    /// Read every pixel back to its nearest base entry and write it out as
    /// that entry of `display`, whether or not the display recolours: with
    /// the display equal to the base this is the frame quantised to the
    /// palette, which is what the original's eight-bit display did to every
    /// frame it showed. The eight-bit look's post-pass on the software
    /// device (`MERCS_EIGHT_BIT`), labelled Enhanced-of-the-past.
    pub fn quantise(&self, target: &mut Framebuffer, display: &DisplayPalette) {
        for pixel in &mut target.colour {
            let index = self.nearest[cell_of([pixel[0], pixel[1], pixel[2]])];
            let entry = display[usize::from(index)];
            *pixel = [entry[0], entry[1], entry[2], pixel[3]];
        }
    }
}

/// A palette transition that is arithmetic on a colour.
///
/// The recovered fade blends two tables entry by entry. Where one of them
/// is one colour at every entry — the neutral black a mission opens from,
/// slot 16, and the nuke's white, slot 18, each of which the corpus
/// measured as one colour but a reserved grey ramp — and the other is the
/// base the picture was composed through, every display entry is
/// `constant × weight + base × (1 − weight)`, and a true-colour pixel takes
/// the same blend with no read-back and no cell. That is
/// `MERCS_FADES=analytic`'s pass, labelled Enhanced: what the original's
/// display shows through the opening fade-in, the nuke's white-out and its
/// return, quantisation-free. The one departure is the ramp: a grey there
/// stays in the original and a colour cannot tell that grey from the same
/// grey at another index, so this blends it like the rest — as the
/// read-back already did for black, the common one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    /// The constant table's colour, widened.
    pub constant: [u8; 3],
    /// Its weight in 255ths: the one texel the hardware device carries it
    /// in, and the rounding both devices share.
    pub weight: u8,
}

impl Transition {
    /// One colour through the transition, rounded.
    #[must_use]
    pub fn blend(&self, colour: [u8; 3]) -> [u8; 3] {
        let weight = u32::from(self.weight);
        std::array::from_fn(|c| {
            ((u32::from(colour[c]) * (255 - weight) + u32::from(self.constant[c]) * weight + 127)
                / 255) as u8
        })
    }

    /// The frame through the transition, the alpha left alone.
    pub fn apply(&self, target: &mut Framebuffer) {
        if self.weight == 0 {
            return;
        }
        for pixel in &mut target.colour {
            let [r, g, b] = self.blend([pixel[0], pixel[1], pixel[2]]);
            pixel[0] = r;
            pixel[1] = g;
            pixel[2] = b;
        }
    }
}

/// **The palette's read-back through the cockpit's glass alone** (wave 5,
/// B12; the owner's note 3 of stage 7, Enhanced only): the flash's
/// recolouring ([`PaletteRemap::apply`]) where the frame shows the world,
/// and the cockpit's own pixels, those nearer than `cockpit_depth` in the
/// device's depth (the cockpit pass's slice of the range, which the
/// interior's opaque faces write and its glass does not), kept and lit by
/// a glow: the recoloured world's mean colour over the whole frame (so the
/// glass's share of the view weighs it), times `glow`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassRemap {
    /// The depth under which a pixel is the cockpit's, `0` to `1`.
    pub cockpit_depth: f32,
    /// The glow's strength: the share of the measured mean added, in
    /// proportion to each pixel's own colour and a floor
    /// ([`GlassRemap::FLOOR`]).
    pub glow: f32,
}

impl GlassRemap {
    /// The share of the glow a black pixel still takes, so an unlit panel
    /// warms too: `colour + glow * mean * (FLOOR + colour)`.
    pub const FLOOR: f32 = 0.25;
}

/// **A coloured edge over the frame** (the owner's, 2026-10-02: the heat
/// past the shutdown latch, under the Enhanced HUD; the original has none,
/// `docs/behavior/heat.md`): `colour` blended in towards the frame's edges,
/// none in the middle, `strength` at the corners. Both devices draw it the
/// same, before the HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vignette {
    pub colour: [u8; 3],
    /// At the corners, `0` to `1`.
    pub strength: f32,
}

impl Vignette {
    /// How far out from the middle the edge begins, a share of the way to a
    /// corner.
    pub const INNER: f32 = 0.55;

    /// **Its weight at a point** of a `width` by `height` frame (a pixel's
    /// centre): the distance from the middle as a share of the way to a
    /// corner, eased in past [`Self::INNER`] and squared, times the
    /// strength. The tail shader's `fs_vignette` is the same.
    #[must_use]
    pub fn weight(&self, x: f32, y: f32, width: f32, height: f32) -> f32 {
        let u = (x / width - 0.5) * 2.0;
        let v = (y / height - 0.5) * 2.0;
        let d = ((u * u + v * v) * 0.5).sqrt();
        let t = ((d - Self::INNER) / (1.0 - Self::INNER)).clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        self.strength.clamp(0.0, 1.0) * s * s
    }

    /// The frame through it, the alpha left alone.
    pub fn apply(&self, target: &mut Framebuffer) {
        if self.strength <= 0.0 {
            return;
        }
        let (w, h) = (target.width as f32, target.height as f32);
        let width = target.width as usize;
        for (i, pixel) in target.colour.iter_mut().enumerate() {
            let (x, y) = ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
            let k = self.weight(x, y, w, h);
            if k <= 0.0 {
                continue;
            }
            // The tint has three channels, so the zip leaves alpha alone.
            for (channel, &tint) in pixel.iter_mut().zip(&self.colour) {
                let mixed = f32::from(*channel) * (1.0 - k) + f32::from(tint) * k;
                *channel = mixed.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

fn cell_of(colour: [u8; 3]) -> usize {
    let shift = 8 - READ_BACK_BITS;
    (usize::from(colour[0] >> shift) << (READ_BACK_BITS * 2))
        | (usize::from(colour[1] >> shift) << READ_BACK_BITS)
        | usize::from(colour[2] >> shift)
}

/// The centre of a read-back cell, as the colour searched for.
fn cell_colour(cell: usize) -> [u8; 3] {
    let mask = (1usize << READ_BACK_BITS) - 1;
    let shift = 8 - READ_BACK_BITS;
    let half = (1u8 << shift) / 2;
    let channel = |bits: usize| ((bits as u8) << shift) | half;
    [
        channel((cell >> (READ_BACK_BITS * 2)) & mask),
        channel((cell >> READ_BACK_BITS) & mask),
        channel(cell & mask),
    ]
}

fn distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3)
        .map(|i| {
            let d = i32::from(a[i]) - i32::from(b[i]);
            (d * d) as u32
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The light view's smoothed read-back** (`smoothed_toward`; the
    /// owner's note on checklist 17): with the display at the base each
    /// cell keeps its own colour, so the fade starts at the frame; at the
    /// held palette two cells of one luminance take one colour whatever
    /// their hue; halfway is halfway. The held palette here is no function
    /// of brightness, as the light amplification's is not.
    #[test]
    fn the_smoothed_read_back_goes_by_luminance_and_fades() {
        let mut base = [[0u8; 3]; 256];
        let mut toward = [[0u8; 3]; 256];
        for i in 0..256usize {
            let v = i as u8;
            base[i] = if i % 2 == 0 { [v, v, v] } else { [0, v / 2, v] };
            toward[i] = if i % 2 == 0 {
                [v, 0, 0]
            } else {
                [255 - v, 0, 0]
            };
        }
        let nearest = PaletteRemap::new(base);
        assert!(!nearest.smoothed());
        let smooth = nearest.clone().smoothed_toward(toward);
        assert!(smooth.smoothed());
        let cells = 1usize << (READ_BACK_BITS * 3);
        let at_base = smooth.composed(&base);
        for (cell, colour) in at_base.iter().enumerate() {
            let own = cell_colour(cell);
            assert_eq!(
                *colour,
                [own[0], own[1], own[2], 0],
                "a clear alpha: read between cells"
            );
        }
        let held = smooth.composed(&toward);
        let mut by_level: std::collections::HashMap<usize, (usize, [u8; 4])> =
            std::collections::HashMap::new();
        let mut compared = 0;
        for (cell, shown) in held.iter().enumerate() {
            let level = luminance(cell_colour(cell)).round() as usize;
            match by_level.get(&level) {
                Some((other, colour)) => {
                    assert_eq!(shown, colour, "cells {other} and {cell}, level {level}");
                    compared += 1;
                }
                None => {
                    by_level.insert(level, (cell, *shown));
                }
            }
        }
        assert!(compared > 30_000, "{compared}");
        let mut halfway = base;
        for (h, t) in halfway.iter_mut().zip(&toward) {
            for i in 0..3 {
                h[i] = ((u16::from(h[i]) + u16::from(t[i])) / 2) as u8;
            }
        }
        let half = smooth.composed(&halfway);
        for cell in (0..cells).step_by(97) {
            for i in 0..3 {
                let mid = (i32::from(at_base[cell][i]) + i32::from(held[cell][i])) / 2;
                assert!((i32::from(half[cell][i]) - mid).abs() <= 2, "cell {cell}");
            }
        }
        // The nearest read-back is untouched by the smoothed one's being.
        assert_eq!(
            nearest.composed(&toward)[0][..3],
            toward[nearest.index_of([4, 4, 4]) as usize]
        );
    }

    /// **The heat's red edge**: none in the middle, its strength at the
    /// corners, growing outward; and the frame through it red at a corner
    /// and untouched in the middle.
    #[test]
    fn the_vignette_is_red_at_the_edges_and_clear_in_the_middle() {
        let edge = Vignette {
            colour: [150, 8, 4],
            strength: 0.5,
        };
        assert_eq!(edge.weight(960.0, 540.0, 1920.0, 1080.0), 0.0);
        assert!((edge.weight(0.0, 0.0, 1920.0, 1080.0) - 0.5).abs() < 1e-6);
        let along: Vec<f32> = (0..=10)
            .map(|i| edge.weight(960.0 + 96.0 * i as f32, 540.0, 1920.0, 1080.0))
            .collect();
        assert!(along.windows(2).all(|w| w[1] >= w[0]), "{along:?}");
        let mut frame = Framebuffer::new(64, 36);
        for pixel in &mut frame.colour {
            *pixel = [100, 100, 100, 255];
        }
        edge.apply(&mut frame);
        assert_eq!(
            frame.colour[18 * 64 + 32],
            [100, 100, 100, 255],
            "the middle"
        );
        let corner = frame.colour[0];
        assert!(
            corner[0] > 100 && corner[1] < 100 && corner[3] == 255,
            "{corner:?}"
        );
    }

    fn greys() -> DisplayPalette {
        let mut palette = [[0u8; 3]; 256];
        for (index, entry) in palette.iter_mut().enumerate() {
            let level = (index as u8) & !3;
            *entry = [level, level, level];
        }
        palette
    }

    /// A colour reads back to the base entry nearest its cell's centre, which
    /// is within half a cell of the colour itself.
    #[test]
    fn a_colour_reads_back_to_the_nearest_base_entry() {
        let remap = PaletteRemap::new(greys());
        for level in [0u8, 8, 100, 200, 255] {
            let entry = remap.base()[remap.index_of([level, level, level]) as usize];
            assert!(
                (i32::from(entry[0]) - i32::from(level)).abs() <= 4,
                "{level} read back as {entry:?}"
            );
        }
        // A colour off the grey axis lands on the grey nearest its centre cell.
        let entry = remap.base()[remap.index_of([255, 0, 0]) as usize];
        assert!(entry[0] > 60 && entry[0] < 120, "{entry:?}");
    }

    #[test]
    fn a_frame_is_recoloured_through_the_display_palette_and_left_alone_on_the_base() {
        let remap = PaletteRemap::new(greys());
        let mut frame = Framebuffer::new(2, 1);
        frame.colour[0] = [200, 200, 200, 255];
        frame.colour[1] = [8, 8, 8, 255];
        // The display palette: every entry shifted to red.
        let mut display = greys();
        for entry in &mut display {
            *entry = [255, entry[1] / 2, 0];
        }
        let expected: Vec<[u8; 4]> = frame
            .colour
            .iter()
            .map(|p| {
                let e = display[remap.index_of([p[0], p[1], p[2]]) as usize];
                [e[0], e[1], e[2], 255]
            })
            .collect();
        remap.apply(&mut frame, &display);
        assert_eq!(frame.colour, expected);
        assert_eq!(frame.colour[0][0], 255, "shifted to red");
        assert!(
            frame.colour[0][1] > frame.colour[1][1],
            "the brighter grey stays brighter"
        );
        // The base palette on display is the identity, and does not quantise.
        let mut untouched = Framebuffer::new(1, 1);
        untouched.colour[0] = [201, 77, 13, 255];
        remap.apply(&mut untouched, remap.base());
        assert_eq!(untouched.colour[0], [201, 77, 13, 255]);
    }

    /// The transition: nothing at weight zero, the constant at full, the
    /// rounded blend between, and the alpha untouched.
    #[test]
    fn a_transition_blends_every_pixel_towards_its_constant() {
        let mut frame = Framebuffer::new(2, 1);
        frame.colour[0] = [200, 100, 0, 77];
        frame.colour[1] = [0, 0, 0, 255];
        let none = Transition {
            constant: [255, 255, 255],
            weight: 0,
        };
        none.apply(&mut frame);
        assert_eq!(frame.colour[0], [200, 100, 0, 77]);
        let half = Transition {
            constant: [255, 255, 255],
            weight: 128,
        };
        assert_eq!(half.blend([200, 100, 0]), [228, 178, 128]);
        assert_eq!(half.blend([255, 255, 255]), [255, 255, 255]);
        let full = Transition {
            constant: [0, 0, 0],
            weight: 255,
        };
        full.apply(&mut frame);
        assert_eq!(frame.colour[0], [0, 0, 0, 77], "the alpha is left alone");
        assert_eq!(frame.colour[1], [0, 0, 0, 255]);
    }

    /// The eight-bit look: quantised through the base, a colour off the
    /// palette becomes the nearest entry, and a colour on it stays.
    #[test]
    fn quantising_through_the_base_snaps_every_colour_to_an_entry() {
        let remap = PaletteRemap::new(greys());
        let mut frame = Framebuffer::new(2, 1);
        frame.colour[0] = [201, 77, 13, 77];
        frame.colour[1] = [100, 100, 100, 255];
        remap.quantise(&mut frame, remap.base());
        let snapped = frame.colour[0];
        assert_eq!(snapped[0], snapped[1], "a grey");
        assert_eq!(snapped[1], snapped[2]);
        assert_eq!(snapped[0] & 3, 0, "one of the base's entries");
        assert_eq!(snapped[3], 77, "the alpha is left alone");
        assert_eq!(
            frame.colour[1],
            [100, 100, 100, 255],
            "on the palette already"
        );
    }
}
