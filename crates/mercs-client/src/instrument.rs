//! **The instrument canvas** (`docs/PLAN_ENHANCED_HUD.md`, step E1): what
//! the Enhanced HUD and the cockpit's displays draw through, at any size,
//! flat or on a plane turned in 3D.
//!
//! **Shapes, not pixels.** A drawing is recorded as instances, each a shape
//! whose edge is antialiased by its distance from the pixel: a segment of a
//! width with round ends, an arc of a ring, a disc, a rectangle (rounded,
//! filled or stroked inside its edge), a convex quad (a triangle is one
//! with its last corner repeated), and a glyph. Every instance carries its
//! colour and has been clipped to the canvas's clip and the target before
//! it is recorded, so a backend fills exactly its quad.
//!
//! **Panels: the HUD in 3D** (the owner, 2026-09-28: "we're going to need
//! 3D support in the HUD anyway ... essential for the VR mode later"). An
//! element draws on a [`Panel`] exactly as it draws flat: a plane through a
//! point of the frame, turned about it in 3D and seen through the HUD's
//! camera, which is a homography from the plane to the frame. Straight
//! lines stay straight, so a shape's bounds project to a quad; each pixel
//! of it is taken back onto the plane by the inverse, and the shape's
//! distance and its antialiasing are measured there, against the size a
//! pixel has on the plane at that point. So a far edge is as smooth as a
//! near one, and text foreshortens with its plane. The flat panel is the
//! identity and draws as the canvas always has. A VR eye is another camera:
//! one homography a panel an eye.
//!
//! **Two backends, one law.** [`rasterise`] draws the instances on the CPU,
//! into the software device's frame or a layer. The hardware device draws
//! the same packed bytes (`hardware/instrument.rs`, `instrument.wgsl`),
//! each pixel's coverage by the same functions. The headless test at the
//! foot of this file holds the two to within a few levels of each other.
//! Colours are sRGB bytes, blended as bytes, premultiplied, source over:
//! the frame's own law, and a layer's.
//!
//! **Text from a glyph cache** ([`GlyphAtlas`]): the shell's Barlow
//! Condensed rasterised at the sizes drawn, into one coverage texture that
//! grows as new glyphs are asked for, sampled bilinearly (texel for texel
//! when flat). At the fixed sizes a HUD draws, that is sharper than a
//! distance field, which the plan proposed.
//!
//! **Angles** are radians clockwise from twelve o'clock, as a gauge or a
//! compass reads; the canvas's y runs down.
// The canvas's whole vocabulary: step E1 draws the heat bar with some of it,
// the review sheet with all of it, and the later steps take the rest.
#![allow(dead_code)]
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use std::collections::HashMap;

/// A colour: sRGB bytes and straight alpha.
pub type Colour = [u8; 4];

/// The shapes a backend knows, by the number both write in an instance.
pub const SEGMENT: u32 = 0;
pub const ARC: u32 = 1;
pub const DISC: u32 = 2;
pub const RECT: u32 = 3;
pub const CONVEX: u32 = 4;
pub const GLYPH: u32 = 5;
/// **A map layer** ([`MapLayer`], 2026-10-12): the dash radar's ground
/// contours drawn once into a texture of their own and turned and moved
/// under the radar each frame. The device's alone: the CPU's coverage draws
/// none, so a canvas whose device cannot draw maps ([`Canvas::maps`]) is
/// handed the contours as lines instead.
pub const MAP: u32 = 6;
/// **An annular sector** (ADR 0231, the lance's radial command overlay): a
/// ring's band between two radii and two angles, each straight side drawn
/// a fixed distance inside its radius so the gap between neighbours is
/// parallel; filled, or stroked along its outline. A thick arc's round ends
/// cannot draw it, and quads laid side by side seam a translucent fill.
pub const SECTOR: u32 = 7;
/// The most panels one drawing may use, the flat one among them.
pub const MAX_PANELS: usize = 64;
/// **A glitch's jolt at full strength**, pixels, and its most static
/// streaks a panel ([`Canvas::glitch`]).
pub const GLITCH_JOLT: f32 = 44.0;
const GLITCH_STREAKS: f32 = 8.0;
/// How many ticks a glitch's pattern holds before the next.
const GLITCH_BEAT: u32 = 3;

/// **One instance** as both backends read it: the quad it fills (whole
/// pixels of the frame, clipped), eight numbers whose meaning is its
/// shape's, in its panel's plane, its shape, its colour and its panel.
///
/// - segment: `a`, `b`, width;
/// - arc: centre, radius, width, start, sweep;
/// - disc: centre, radius;
/// - rect: the unclipped rectangle's corners, the corners' radius, and a
///   stroke's width inside the edge (0 fills);
/// - convex: four corners;
/// - glyph: the bitmap's corner on the plane, its corner in the atlas;
/// - map: on the map's own plane (a texel a unit), the radar's centre, the
///   pulse's edge (negative for none) and its reach, the channel (0 the
///   minor lines, 1 the major, or 2 and the major's resting alpha for both
///   in one, the minor's in the colour: K8), the alpha the pulse lifts a
///   line to, and
///   the map's size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
    pub quad: [f32; 4],
    pub p: [f32; 8],
    pub kind: u32,
    pub colour: Colour,
    pub panel: u32,
}

/// One instance's bytes: the quad, the eight numbers, the shape, the
/// colour, the panel.
pub const STRIDE: usize = 4 * (4 + 8 + 1 + 1 + 1);

impl Instance {
    fn bytes(&self, out: &mut Vec<u8>) {
        for f in self.quad.iter().chain(&self.p) {
            out.extend_from_slice(&f.to_le_bytes());
        }
        out.extend_from_slice(&self.kind.to_le_bytes());
        out.extend_from_slice(&u32::from_le_bytes(self.colour).to_le_bytes());
        out.extend_from_slice(&self.panel.to_le_bytes());
    }
}

/// The instances' bytes, as the device takes them.
#[must_use]
pub fn pack(instances: &[Instance]) -> Vec<u8> {
    let mut out = Vec::with_capacity(instances.len() * STRIDE);
    for i in instances {
        i.bytes(&mut out);
    }
    out
}

// ------------------------------------------------------------ the panels

/// A 3 by 3 matrix, rows first.
pub type Matrix3 = [f32; 9];

/// Where `m` takes the point `p`, divided through.
#[must_use]
pub fn apply(m: &Matrix3, p: [f32; 2]) -> [f32; 2] {
    let w = m[6] * p[0] + m[7] * p[1] + m[8];
    [
        (m[0] * p[0] + m[1] * p[1] + m[2]) / w,
        (m[3] * p[0] + m[4] * p[1] + m[5]) / w,
    ]
}

fn invert(m: &Matrix3) -> Option<Matrix3> {
    let [a, b, c, d, e, f, g, h, i] = *m;
    let co = [
        e * i - f * h,
        c * h - b * i,
        b * f - c * e,
        f * g - d * i,
        a * i - c * g,
        c * d - a * f,
        d * h - e * g,
        b * g - a * h,
        a * e - b * d,
    ];
    let det = a * co[0] + b * co[3] + c * co[6];
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = co.map(|v| v / det);
    // Scaled so its corner is one, as a flat panel's is.
    let k = if inv[8].abs() > 1e-12 { inv[8] } else { 1.0 };
    Some(inv.map(|v| v / k))
}

/// **A plane the HUD draws on**: the homography taking its points to the
/// frame's pixels, and its inverse, which the backends take a pixel back
/// onto the plane by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    pub forward: Matrix3,
    pub inverse: Matrix3,
}

/// The HUD camera's vertical field, as the cockpit's (ADR 0044): 60 degrees.
pub const HUD_FIELD: f32 = std::f32::consts::FRAC_PI_3;

impl Panel {
    /// The frame itself.
    pub const FLAT: Panel = Panel {
        forward: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        inverse: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };

    /// **A plane turned in 3D**: the frame's own plane, at the HUD camera's
    /// focal distance (so a point drawn on it flat lands where it would
    /// have), turned about `anchor` (a point of the frame, in pixels) by
    /// `tilt` about the frame's horizontal (positive takes its top away),
    /// then `yaw` about its vertical (positive takes its right away), after
    /// `roll` in its own plane (clockwise), all in radians; seen from the
    /// camera centred on the frame, `field` its vertical field.
    #[must_use]
    pub fn posed(
        size: (u32, u32),
        anchor: [f32; 2],
        tilt: f32,
        yaw: f32,
        roll: f32,
        field: f32,
    ) -> Panel {
        let (cx, cy) = (size.0 as f32 / 2.0, size.1 as f32 / 2.0);
        let focal = cy / (field / 2.0).tan();
        // The plane's own axes, turned: roll in the plane, then tilt about
        // x (a point above, -y, goes away, +z), then yaw about y (a point
        // right, +x, goes away).
        let turn = |v: [f32; 3]| {
            let (sr, cr) = roll.sin_cos();
            let v = [v[0] * cr - v[1] * sr, v[0] * sr + v[1] * cr, v[2]];
            let (st, ct) = tilt.sin_cos();
            let v = [v[0], v[1] * ct + v[2] * st, -v[1] * st + v[2] * ct];
            let (sy, cy_) = yaw.sin_cos();
            [v[0] * cy_ - v[2] * sy, v[1], v[0] * sy + v[2] * cy_]
        };
        let (eu, ev) = (turn([1.0, 0.0, 0.0]), turn([0.0, 1.0, 0.0]));
        // A point of the plane: P = eu u + ev v + t, the anchor where it was.
        let a = [anchor[0] - cx, anchor[1] - cy, focal];
        let t: [f32; 3] = std::array::from_fn(|k| a[k] - eu[k] * anchor[0] - ev[k] * anchor[1]);
        let rows = |k: usize| [eu[k], ev[k], t[k]];
        let (x, y, z) = (rows(0), rows(1), rows(2));
        let mut m = [0.0; 9];
        for c in 0..3 {
            m[c] = focal * x[c] + cx * z[c];
            m[3 + c] = focal * y[c] + cy * z[c];
            m[6 + c] = z[c];
        }
        let k = m[8];
        let forward = m.map(|v| v / k);
        match invert(&forward) {
            Some(inverse) => Panel { forward, inverse },
            None => Panel::FLAT,
        }
    }

    /// **The same plane, what is drawn on it stretched** along its own
    /// vertical by `k` about the height `about`: still one plane in space,
    /// its content laid out `k` times as long up it. A steeply tilted plane
    /// foreshortens an element to a sliver; stretched, it stands as tall on
    /// the frame as the element was drawn, as a console's markings run far
    /// up a surface nearly flat to the eye.
    #[must_use]
    pub fn stretched(&self, about: f32, k: f32) -> Panel {
        // forward times S, S taking (u, v) to (u, about + (v - about) k).
        let s = [1.0, 0.0, 0.0, 0.0, k, about * (1.0 - k), 0.0, 0.0, 1.0];
        let f = &self.forward;
        let forward: Matrix3 = std::array::from_fn(|i| {
            let (r, c) = (i / 3, i % 3);
            (0..3).map(|j| f[r * 3 + j] * s[j * 3 + c]).sum()
        });
        match invert(&forward) {
            Some(inverse) => Panel { forward, inverse },
            None => *self,
        }
    }

    /// **A plane from its homography** to the frame, the flat one where it
    /// has no inverse: for a slant or a widening in the frame's own plane,
    /// which no turn in 3D gives.
    #[must_use]
    pub fn from_forward(forward: Matrix3) -> Panel {
        match invert(&forward) {
            Some(inverse) => Panel { forward, inverse },
            None => Panel::FLAT,
        }
    }

    /// **The same plane, what is drawn on it widened** across by `k` about
    /// the line `x = about`: what lies on that line stays, the rest runs `k`
    /// times as far from it. Text far up a steep plane narrows with its
    /// depth; widened, it reads as wide as it was drawn.
    #[must_use]
    pub fn widened(&self, about: f32, k: f32) -> Panel {
        // forward times W, W taking (u, v) to (about + (u - about) k, v).
        let w = [k, 0.0, about * (1.0 - k), 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let f = &self.forward;
        let forward: Matrix3 = std::array::from_fn(|i| {
            let (r, c) = (i / 3, i % 3);
            (0..3).map(|j| f[r * 3 + j] * w[j * 3 + c]).sum()
        });
        match invert(&forward) {
            Some(inverse) => Panel { forward, inverse },
            None => *self,
        }
    }

    /// **The stretch that keeps an element's height**: along the plane, how
    /// far to stretch what is drawn from `foot` up to `top` (both the flat
    /// frame's) so its top lands `keep` of that height above the foot on the
    /// frame, by halving. 1 where the plane already stands so tall or no
    /// stretch reaches it.
    #[must_use]
    pub fn keeping_height(&self, foot: [f32; 2], top: f32, keep: f32) -> f32 {
        let goal = foot[1] - (foot[1] - top) * keep;
        let lands = |k: f32| apply(&self.stretched(foot[1], k).forward, [foot[0], top])[1];
        if lands(1.0) <= goal {
            return 1.0;
        }
        let (mut low, mut high) = (1.0f32, 64.0f32);
        // Past the plane's horizon a stretch lands nowhere: none reaches.
        let reached = lands(high);
        if reached.is_nan() || reached > goal {
            return 1.0;
        }
        for _ in 0..40 {
            let mid = (low + high) / 2.0;
            if lands(mid) <= goal {
                high = mid;
            } else {
                low = mid;
            }
        }
        high
    }
}

/// The panels' inverses as the device takes them: three rows of four a
/// panel.
#[must_use]
pub fn pack_panels(panels: &[Panel]) -> Vec<u8> {
    let mut out = Vec::with_capacity(panels.len() * 48);
    for p in panels {
        for row in p.inverse.chunks(3) {
            for f in row.iter().chain(std::iter::once(&0.0)) {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
    }
    out
}

// ------------------------------------------------------------ the glyphs

/// The face every instrument writes in: the shell's Barlow Condensed, its
/// semibold (`crates/mercs-client/fonts/`, SIL Open Font Licence).
pub(crate) const FACE: &[u8] = include_bytes!("../fonts/BarlowCondensed-SemiBold.ttf");
/// The glyph atlas's side, texels.
pub const ATLAS_SIDE: u32 = 2048;

/// Where one glyph at one size sits in the atlas, and where its bitmap sits
/// against the pen on the baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    left: i32,
    top: i32,
}

/// A rim's key in the atlas ([`GlyphAtlas::rim`]).
type RimKey = (GlyphId, u32, u32, [RimCopy; RIM_COPIES], u8);

/// **Where one of a rim's copies lands** ([`Canvas::text_rimmed`]): whole
/// pixels across from the glyph's own pen, its pen's quarter of a pixel
/// there, and whole pixels down from the line's baseline.
pub type RimCopy = (i8, u8, i8);

/// **The glyph cache**: every glyph drawn so far, at every size, as
/// coverage in one texture, packed in shelves a texel apart; and the
/// images drawn so far (a coverage mask each, the Mech panels'
/// silhouettes), by their caller's key. `revision` changes whenever a
/// texel does, so a device uploads it only then. Full, it starts over.
pub struct GlyphAtlas {
    font: FontRef<'static>,
    pub texels: Vec<u8>,
    pub revision: u64,
    /// How many times it has filled and started over: each one a frame
    /// whose earlier glyphs read texels already replaced.
    pub restarts: u32,
    /// **Which atlas this is**, unique in the process: with `restarts`, it
    /// says whether a drawing kept from before still reads the glyphs where
    /// they are (the cockpit screens' cache, task B4).
    pub id: u64,
    slots: HashMap<(GlyphId, u32, u32, [u8; 2]), Option<Slot>>,
    images: HashMap<u64, Option<Slot>>,
    /// Each glyph's rim ([`GlyphAtlas::rim`]) by its glyph, sizes, where its
    /// copies land and its colour's alpha.
    rims: HashMap<RimKey, Option<Slot>>,
    shelf: (u32, u32, u32),
    /// **The map layer** the [`MAP`] instances read: kept with the atlas
    /// because the atlas is what lasts from frame to frame and reaches both
    /// the canvas and the device.
    pub map: MapLayer,
}

/// **A texture drawn once and placed by each frame** ([`MAP`]): two
/// channels of coverage a texel, rows first, `size` texels (or as
/// `format` says); `revision` moves
/// when the texels do. `origin` is the world's `x` and `z` at texel `(0, 0)`'s
/// corner, `texel` the world units a texel spans, and `key` what its owner
/// drew it from, to say when to draw it again.
#[derive(Debug, Clone, Default)]
pub struct MapLayer {
    pub texels: Vec<u8>,
    pub size: [u32; 2],
    pub revision: u64,
    pub origin: [f64; 2],
    pub texel: f64,
    pub key: u64,
    /// **Where the map holds a line** (K8): for each [`MAP_BLOCK`] by
    /// [`MAP_BLOCK`] block of texels, rows first, whether any texel there
    /// is above nothing in either channel. Empty where unknown: then every
    /// block may.
    pub blocks: Vec<bool>,
    /// **How the texels are laid out** (`crate::radar_map`'s
    /// `MERCS_RADAR_MAP_FORMAT`): two channels a texel by default; one, the
    /// contours' strength, for `r8`; that one as BC4 blocks for `bc4`,
    /// `texels` then the blocks of `format.padded(size)`.
    pub format: MapFormat,
    /// **The CPU copy freed** (the owner's, 2026-11-01): the device that
    /// took the map up holds the texels, and `texels` is empty though the
    /// map is drawn ([`Self::drawn`]). The rest stays: the blocks, the
    /// size, where it lies, its key and its revision.
    pub freed: bool,
    /// **A device asked for the map after its texels went** (one made
    /// later, or another on the same atlas): its owner draws it again,
    /// the map as it stands placed until the new one lands.
    pub lost: bool,
    /// **The CPU copy kept for good**: two devices have drawn from this
    /// atlas's map (a headset's and a window's, or a test's pair), and
    /// freeing it for one would draw it again for the other every time
    /// they took turns. Carried from map to map ([`Self::taken_up`]).
    pub keep: bool,
    /// The stores that have taken this map up
    /// ([`mercs_render::device::InstrumentMapHeld::store`]).
    pub stores: Vec<u64>,
}

/// How a [`MapLayer`]'s texels are laid out.
pub use mercs_render::device::InstrumentMapFormat as MapFormat;

/// What a device says of the map it holds.
pub use mercs_render::device::InstrumentMapHeld as MapHeld;

/// The side of a [`MapLayer`]'s block, texels.
pub const MAP_BLOCK: u32 = 8;

/// **Whether any texel within `[x0, y0, x1, y1]`** (texels, the map's own,
/// the ends included) of a map `size` texels whose blocks are `blocks`
/// ([`MapLayer::blocks`]) may hold a line: none past its edge, every one
/// where the blocks are unknown.
#[must_use]
pub fn holds_lines(blocks: &[bool], size: [u32; 2], b: [f64; 4]) -> bool {
    let [w, h] = size;
    let across = w.div_ceil(MAP_BLOCK);
    let down = h.div_ceil(MAP_BLOCK);
    if blocks.is_empty() || blocks.len() != (across * down) as usize {
        return true;
    }
    if b[2] < 0.0 || b[3] < 0.0 || b[0] >= f64::from(w) || b[1] >= f64::from(h) {
        return false;
    }
    let block = |v: f64, n: u32| ((v.max(0.0) as u32) / MAP_BLOCK).min(n - 1);
    let (x0, x1) = (block(b[0], across), block(b[2], across));
    let (y0, y1) = (block(b[1], down), block(b[3], down));
    (y0..=y1).any(|y| (x0..=x1).any(|x| blocks[(y * across + x) as usize]))
}

impl MapLayer {
    /// [`holds_lines`] of this map.
    #[must_use]
    pub fn holds_lines(&self, b: [f64; 4]) -> bool {
        holds_lines(&self.blocks, self.size, b)
    }

    /// **Whether a map is drawn**, its texels here or [`Self::freed`]
    /// once a device took them; not before the first.
    #[must_use]
    pub fn drawn(&self) -> bool {
        !self.texels.is_empty() || self.freed
    }

    /// **A new map in this one's place**: its revision the next, and the
    /// copy [`Self::keep`]-ed if this one's was.
    pub fn taken_up(&mut self, next: MapLayer) {
        let (revision, keep) = (self.revision + 1, self.keep);
        *self = MapLayer {
            revision,
            keep,
            freed: false,
            lost: false,
            stores: Vec::new(),
            ..next
        };
    }

    /// **What the device drawing `atlas`'s map holds**, after it was handed
    /// the map (`held`, `None` where it draws no maps or has made no store):
    /// where it holds this one, the texels are freed (unless kept); where
    /// it holds another after they were freed, the map is [`Self::lost`]
    /// and kept from now on, since two stores read the atlas. A device
    /// that holds another while the texels are here takes them up when it
    /// next draws a screen.
    pub fn device_holds(&mut self, atlas: u64, held: Option<MapHeld>) {
        let Some(held) = held else {
            return;
        };
        if !self.drawn() {
            return;
        }
        if (held.atlas, held.revision) == (atlas, self.revision) {
            if !self.stores.contains(&held.store) {
                self.stores.push(held.store);
            }
            self.keep |= self.stores.len() > 1;
            if !self.keep && !self.freed {
                println!(
                    "radar map: the CPU copy freed, {} bytes, once the device took revision {}",
                    self.texels.len(),
                    self.revision
                );
                self.texels = Vec::new();
                self.freed = true;
            }
        } else if self.freed {
            if !self.lost {
                println!(
                    "radar map: a device holds another map than revision {} and its texels were freed: drawn again, and kept for every device from now on",
                    self.revision
                );
            }
            self.lost = true;
            self.keep = true;
        }
    }

    /// **The blocks of `texels`**, `size` texels of two channels: whether
    /// each [`MAP_BLOCK`]-texel block holds a texel above nothing.
    #[must_use]
    pub fn blocks_of(texels: &[u8], size: [u32; 2]) -> Vec<bool> {
        Self::blocks_of_channels(texels, size, 2)
    }

    /// [`Self::blocks_of`] for `texels` of `channels` bytes a texel (one
    /// for the `r8` and `bc4` maps' strength, found before it is encoded).
    #[must_use]
    pub fn blocks_of_channels(texels: &[u8], size: [u32; 2], channels: usize) -> Vec<bool> {
        let [w, h] = size;
        let across = w.div_ceil(MAP_BLOCK);
        let down = h.div_ceil(MAP_BLOCK);
        let mut blocks = vec![false; (across * down) as usize];
        let row_bytes = w as usize * channels;
        for y in 0..h {
            let row = &texels[y as usize * row_bytes..(y as usize + 1) * row_bytes];
            for (x, texel) in row.chunks_exact(channels).enumerate() {
                if texel.iter().any(|&v| v != 0) {
                    blocks[((y / MAP_BLOCK) * across + x as u32 / MAP_BLOCK) as usize] = true;
                }
            }
        }
        blocks
    }
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphAtlas {
    #[must_use]
    pub fn new() -> Self {
        Self {
            font: FontRef::try_from_slice(FACE).expect("the shell's font parses"),
            texels: vec![0; (ATLAS_SIDE * ATLAS_SIDE) as usize],
            revision: 1,
            restarts: 0,
            id: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            slots: HashMap::new(),
            images: HashMap::new(),
            rims: HashMap::new(),
            shelf: (1, 1, 0),
            map: MapLayer::default(),
        }
    }

    /// A size to the half pixel, which the cache keys on.
    fn key(size: f32) -> u32 {
        (size * 2.0).round().max(2.0) as u32
    }

    /// **A glyph's place in the atlas** at `size` pixels across and down
    /// (each to the half pixel), its pen `quarter` quarters of a pixel
    /// right and down of a whole one (0 to 3 each): the sizes differ where a
    /// glyph is drawn on a plane that widens or foreshortens it, so its
    /// texels are the frame's pixels there, and the offset carries where
    /// its pen truly stands, so a line of them keeps one baseline and its
    /// spacing though each bitmap stands on whole pixels.
    fn slot(&mut self, id: GlyphId, size: [f32; 2], quarter: [u8; 2]) -> Option<Slot> {
        let key = (id, Self::key(size[0]), Self::key(size[1]), quarter);
        if let Some(slot) = self.slots.get(&key) {
            return *slot;
        }
        let px = PxScale {
            x: key.1 as f32 / 2.0,
            y: key.2 as f32 / 2.0,
        };
        let pen = ab_glyph::point(f32::from(quarter[0]) / 4.0, f32::from(quarter[1]) / 4.0);
        let glyph = id.with_scale_and_position(px, pen);
        let slot = self.font.outline_glyph(glyph).and_then(|outline| {
            let bounds = outline.px_bounds();
            let (w, h) = (bounds.width() as u32, bounds.height() as u32);
            if w == 0 || h == 0 || w + 2 > ATLAS_SIDE || h + 2 > ATLAS_SIDE {
                return None;
            }
            let (x, y) = self.place(w, h);
            outline.draw(|gx, gy, c| {
                let at = ((y + gy) * ATLAS_SIDE + x + gx) as usize;
                self.texels[at] = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            });
            self.revision += 1;
            Some(Slot {
                x,
                y,
                w,
                h,
                left: bounds.min.x.floor() as i32,
                top: bounds.min.y.floor() as i32,
            })
        });
        self.slots.insert(key, slot);
        slot
    }

    /// **A glyph's rim on the flat frame** (item 17): the [`RIM_COPIES`]
    /// copies of glyph `id` at `size` that [`Canvas::text_rimmed`] laid
    /// round its line, each where `copies` says it lands (as the copies
    /// were placed, from the pen's own place: [`rim_copies`]), composited
    /// into one coverage as their blending did, each at `alpha` (one less
    /// the product of what each left: drawn at full alpha in the rim's
    /// colour, it covers as the copies did). Its corner is from the glyph's
    /// pen's whole pixel and the line's baseline, as a glyph's is. One
    /// instance a glyph where the copies were sixteen.
    fn rim(
        &mut self,
        id: GlyphId,
        size: [f32; 2],
        copies: [RimCopy; RIM_COPIES],
        alpha: u8,
    ) -> Option<Slot> {
        let key = (id, Self::key(size[0]), Self::key(size[1]), copies, alpha);
        if let Some(slot) = self.rims.get(&key) {
            return *slot;
        }
        // Each copy: its corner from the pen's whole pixel and the
        // baseline, its size, and its coverage, read out as it is made (a
        // copy made later may start the atlas over).
        let mut laid: Vec<([i32; 2], [u32; 2], Vec<u8>)> = Vec::with_capacity(RIM_COPIES);
        for (across, quarter, down) in copies {
            let Some(slot) = self.slot(id, size, [quarter, 0]) else {
                continue;
            };
            let texels: Vec<u8> = (0..slot.h)
                .flat_map(|row| {
                    let at = ((slot.y + row) * ATLAS_SIDE + slot.x) as usize;
                    self.texels[at..at + slot.w as usize].iter().copied()
                })
                .collect();
            laid.push((
                [i32::from(across) + slot.left, i32::from(down) + slot.top],
                [slot.w, slot.h],
                texels,
            ));
        }
        let copies = laid;
        let slot = (!copies.is_empty())
            .then(|| {
                let low = [0, 1].map(|i| copies.iter().map(|c| c.0[i]).min().unwrap_or(0));
                #[allow(clippy::cast_possible_wrap)]
                let high = [0, 1].map(|i| {
                    copies
                        .iter()
                        .map(|c| c.0[i] + c.1[i] as i32)
                        .max()
                        .unwrap_or(0)
                });
                #[allow(clippy::cast_sign_loss)]
                let (w, h) = ((high[0] - low[0]) as u32, (high[1] - low[1]) as u32);
                (w + 2 <= ATLAS_SIDE && h + 2 <= ATLAS_SIDE).then(|| {
                    // What each copy left uncovered, multiplied.
                    let mut clear = vec![1.0f32; (w * h) as usize];
                    let alpha = f32::from(alpha) / 255.0;
                    for (corner, [cw, ch], texels) in &copies {
                        #[allow(clippy::cast_sign_loss)]
                        let (ox, oy) = ((corner[0] - low[0]) as u32, (corner[1] - low[1]) as u32);
                        for row in 0..*ch {
                            for col in 0..*cw {
                                let c = f32::from(texels[(row * cw + col) as usize]) / 255.0;
                                clear[((oy + row) * w + ox + col) as usize] *= 1.0 - alpha * c;
                            }
                        }
                    }
                    let (x, y) = self.place(w, h);
                    for row in 0..h {
                        for col in 0..w {
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            let c = ((1.0 - clear[(row * w + col) as usize]) * 255.0).round() as u8;
                            self.texels[((y + row) * ATLAS_SIDE + x + col) as usize] = c;
                        }
                    }
                    self.revision += 1;
                    Slot {
                        x,
                        y,
                        w,
                        h,
                        left: low[0],
                        top: low[1],
                    }
                })
            })
            .flatten();
        self.rims.insert(key, slot);
        slot
    }

    /// **Room for a bitmap `w` by `h`** on the shelves, a texel from its
    /// neighbours: its corner. Full, the atlas starts over, glyphs and
    /// images alike; what was drawn this frame from the old texels is
    /// redrawn from the new by the next.
    fn place(&mut self, w: u32, h: u32) -> (u32, u32) {
        let (mut x, mut y, mut row) = self.shelf;
        if x + w + 1 > ATLAS_SIDE {
            (x, y, row) = (1, y + row + 1, 0);
        }
        if y + h + 1 > ATLAS_SIDE {
            self.texels.fill(0);
            self.slots.clear();
            self.images.clear();
            self.rims.clear();
            self.restarts += 1;
            (x, y, row) = (1, 1, 0);
        }
        self.shelf = (x + w + 1, y, row.max(h));
        (x, y)
    }

    /// **An image's place in the atlas**: the coverage `texels`, `size`
    /// texels rows first, under `key`, put in the first time it is asked
    /// for. `None` for one too large for the atlas.
    fn image(&mut self, key: u64, size: [u32; 2], texels: &[u8]) -> Option<Slot> {
        if let Some(slot) = self.images.get(&key) {
            return *slot;
        }
        let [w, h] = size;
        let slot = (w > 0 && h > 0 && w + 2 <= ATLAS_SIDE && h + 2 <= ATLAS_SIDE).then(|| {
            let (x, y) = self.place(w, h);
            for (row, line) in texels.chunks(w as usize).take(h as usize).enumerate() {
                let at = ((y + row as u32) * ATLAS_SIDE + x) as usize;
                self.texels[at..at + line.len()].copy_from_slice(line);
            }
            self.revision += 1;
            Slot {
                x,
                y,
                w,
                h,
                left: 0,
                top: 0,
            }
        });
        self.images.insert(key, slot);
        slot
    }

    /// **How full it is**: the share of its rows its shelves have reached.
    #[must_use]
    pub fn filled(&self) -> f32 {
        (self.shelf.1 + self.shelf.2) as f32 / ATLAS_SIDE as f32
    }

    /// A line's advance at `size` pixels, kerned.
    #[must_use]
    pub fn width(&self, size: f32, text: &str) -> f32 {
        self.layout(size, text, |_, _, _| {})
    }

    /// Measuring and recording must add kerning and advance separately,
    /// in the same order: rounding the pen can change its atlas quarter.
    fn layout(
        &self,
        size: f32,
        text: &str,
        mut emit: impl FnMut(GlyphId, Option<f32>, f32),
    ) -> f32 {
        // Every instrument uses FACE. Cache only immutable font units, never
        // atlas positions (which are invalidated by an atlas restart).
        static ASCII: std::sync::OnceLock<[(GlyphId, f32); 128]> = std::sync::OnceLock::new();
        let metrics = |c| {
            let id = self.font.glyph_id(c);
            (id, self.font.h_advance_unscaled(id))
        };
        let ascii = ASCII.get_or_init(|| std::array::from_fn(|i| metrics(char::from(i as u8))));
        let scaled = self.font.as_scaled(PxScale::from(size));
        let scale = scaled.h_scale_factor();
        let mut last = None;
        let mut x = 0.0;
        for c in text.chars() {
            let (id, units) = ascii.get(c as usize).copied().unwrap_or_else(|| metrics(c));
            let kern = last.map(|previous| kerning(&scaled, previous, c));
            if let Some(k) = kern {
                x += k;
            }
            let advance = scale * units;
            x += advance;
            emit(id, kern, advance);
            last = Some(c);
        }
        x
    }

    /// How far the face rises above its baseline and falls below it (a
    /// negative) at `size`, for setting lines one under another.
    #[must_use]
    pub fn metrics(&self, size: f32) -> (f32, f32) {
        let scaled = self.font.as_scaled(PxScale::from(size));
        (scaled.ascent(), scaled.descent())
    }

    /// How far a capital rises above the baseline at `size`, for centring a
    /// line on a point.
    #[must_use]
    pub fn cap_height(&self, size: f32) -> f32 {
        let scaled = self.font.as_scaled(PxScale::from(size));
        let id = scaled.glyph_id('H');
        self.font
            .outline_glyph(id.with_scale_and_position(size, ab_glyph::point(0.0, 0.0)))
            .map_or(scaled.ascent() * 0.7, |o| -o.px_bounds().min.y)
    }
}

/// **A pair's kerning** at `scaled`'s size, pixels: the face's own pair
/// adjustment (`kerning_table`, from its GPOS table, which `ab_glyph`'s
/// `kern` does not read, so every pair had been set at its bare advance).
fn kerning(scaled: &ab_glyph::PxScaleFont<&FontRef<'static>>, first: char, second: char) -> f32 {
    use crate::kerning_table::PAIRS;
    PAIRS
        .binary_search_by(|pair| (pair.0, pair.1).cmp(&(first, second)))
        .map_or(0.0, |at| f32::from(PAIRS[at].2) * scaled.h_scale_factor())
}

/// **A position split into its whole pixel and its quarters** past it (0 to
/// 3), for a glyph rasterised with that fraction and placed on the whole:
/// so a line's glyphs keep their true spacing and baseline to a quarter of
/// a pixel, where rounding each set its gaps a pixel apart (the owner,
/// 2026-09-29: "the kerning could still use some work").
/// **A line laid out** ([`Canvas::lay`]): its width, and each glyph with
/// the kerning before it and its advance.
struct Laid {
    width: f32,
    glyphs: Vec<(GlyphId, Option<f32>, f32)>,
}

/// The copies of a line [`Canvas::text_rimmed`] lays round it for its rim.
pub const RIM_COPIES: usize = 16;

/// All glyphs on a flat line have the same rim radius and baseline. Keep
/// the horizontal offsets fractional until each pen has been added.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn rim_offsets(y: f32, width: f32) -> [(f32, i8); RIM_COPIES] {
    let baseline = y.round();
    std::array::from_fn(|k| {
        let a = k as f32 * std::f32::consts::TAU / RIM_COPIES as f32;
        let down = (y - width * a.cos()).round() - baseline;
        (width * a.sin(), down as i8)
    })
}

#[allow(clippy::cast_possible_truncation)]
fn rim_copies(x: f32, whole: f32, offsets: &[(f32, i8); RIM_COPIES]) -> [RimCopy; RIM_COPIES] {
    offsets.map(|(dx, down)| {
        let (copy, quarter) = quartered(x + dx);
        ((copy - whole) as i8, quarter, down)
    })
}

fn quartered(v: f32) -> (f32, u8) {
    let whole = v.floor();
    let q = ((v - whole) * 4.0).round();
    if q >= 4.0 {
        (whole + 1.0, 0)
    } else {
        (whole, q as u8)
    }
}

// ------------------------------------------------------------ the canvas

/// Where a line of text stands against the point it is drawn at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// **The canvas**: a target's size, a clip stack (in the frame's pixels),
/// the panels drawn on and the one being drawn on, the glyph cache, and the
/// instances recorded.
pub struct Canvas<'a> {
    pub size: (u32, u32),
    pub atlas: &'a mut GlyphAtlas,
    pub instances: Vec<Instance>,
    pub panels: Vec<Panel>,
    panel: u32,
    clips: Vec<[f32; 4]>,
    /// **Whether the device drawing this canvas draws [`MAP`] instances**:
    /// the cockpit's screens' does; the CPU's does not, so a drawing that
    /// could use a map draws its lines instead. Off until its owner says.
    pub maps: bool,
    /// **Whether a shape's quad is cut to the tiles it reaches** (K8,
    /// `crate::radar_map::canvas`): an arc's, a stroked rectangle's and a
    /// long line's, on the flat panel, into rows of [`TRIM_TILE`] tiles,
    /// the tiles its coverage cannot reach left out. Each pixel is covered
    /// by its own place and the instance's numbers alone, so the pixels are
    /// the same. Off until its owner says.
    pub trim: bool,
    /// **Where the drawing's still ground ends** (K8, [`Self::hold_still`]):
    /// the instances before it stand from frame to frame, so a device may
    /// keep them drawn. `None` where none was held, or an edit since
    /// reached back into it.
    pub still: Option<usize>,
    /// **The drawing's layers by name** (K8, [`Self::layer`]), where each
    /// begins, for the radar's census.
    pub layers: Vec<(usize, &'static str)>,
}

/// **The tiles a quad is cut into** (K8, [`Canvas::trim`]), pixels a side.
pub const TRIM_TILE: f32 = 8.0;
/// **How far past where a shape's coverage ends a kept tile may stand**:
/// the coverage reaches half a pixel past its width's half (the shader's
/// `0.5 + (w / 2 - d) / f`, `f` one pixel on the flat panel), and a pixel
/// more is kept for the pixel's own size against the tile's box.
const TRIM_REACH: f32 = 1.5;

/// The nearest and the farthest a box `[x0, y0, x1, y1]` stands from `c`.
fn box_reach(b: [f32; 4], c: [f32; 2]) -> (f32, f32) {
    let near_x = (b[0] - c[0]).max(c[0] - b[2]).max(0.0);
    let near_y = (b[1] - c[1]).max(c[1] - b[3]).max(0.0);
    let far_x = (c[0] - b[0]).abs().max((b[2] - c[0]).abs());
    let far_y = (c[1] - b[1]).abs().max((b[3] - c[1]).abs());
    (near_x.hypot(near_y), far_x.hypot(far_y))
}

impl<'a> Canvas<'a> {
    pub fn new(size: (u32, u32), atlas: &'a mut GlyphAtlas) -> Self {
        Self {
            size,
            atlas,
            instances: Vec::new(),
            panels: vec![Panel::FLAT],
            panel: 0,
            clips: vec![[0.0, 0.0, size.0 as f32, size.1 as f32]],
            maps: false,
            trim: false,
            still: None,
            layers: Vec::new(),
        }
    }

    /// **A layer begins here** (K8): the instances from here to the next
    /// layer are `name`'s, for the radar's census.
    pub fn layer(&mut self, name: &'static str) {
        self.layers.push((self.instances.len(), name));
    }

    /// **The instances so far are the drawing's still ground** (K8): a
    /// device may draw them once and keep them, drawing them again only
    /// when their bytes change. Held only where the first instance is an
    /// opaque fill of the whole canvas on the flat panel, so what is kept
    /// never depends on what lay under it.
    pub fn hold_still(&mut self) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let whole = self.instances.first().is_some_and(|i| {
            i.kind == RECT
                && i.panel == 0
                && i.colour[3] == 255
                && i.p[4] == 0.0
                && i.p[5] == 0.0
                && i.p[0] <= 0.0
                && i.p[1] <= 0.0
                && i.p[2] >= w
                && i.p[3] >= h
                && i.quad == [0.0, 0.0, w, h]
        });
        self.still = whole.then_some(self.instances.len());
    }

    /// An edit reaching back to `mark` lets go of a still ground it
    /// reaches into.
    fn edited_from(&mut self, mark: usize) {
        if self.still.is_some_and(|still| mark < still) {
            self.still = None;
        }
    }

    /// **The map layer cut to the tiles `keep` says it reaches** (K8): as
    /// [`Self::map`], its quad on the frame cut into rows of `tile`
    /// pixels, a tile kept where `keep` (its box on the frame) says the map
    /// may cover a pixel of it.
    pub fn map_cut(
        &mut self,
        size: [f32; 2],
        p: [f32; 8],
        colour: Colour,
        tile: f32,
        keep: impl Fn([f32; 4]) -> bool,
    ) {
        self.put_cut([0.0, 0.0, size[0], size[1]], p, MAP, colour, tile, keep);
    }

    /// **The map layer, `size` texels, on the present plane** ([`MAP`]): a
    /// texel a unit of the plane, its corner at the plane's origin; `p` as
    /// [`Instance`] says, `colour` the lines' at rest.
    pub fn map(&mut self, size: [f32; 2], p: [f32; 8], colour: Colour) {
        self.put([0.0, 0.0, size[0], size[1]], p, MAP, colour);
    }

    /// **Draw on `panel`** from here, until [`Self::flat`]: every point is
    /// the plane's. Past [`MAX_PANELS`], flat.
    pub fn enter(&mut self, panel: Panel) {
        if self.panels.len() < MAX_PANELS {
            self.panels.push(panel);
            self.panel = (self.panels.len() - 1) as u32;
        } else {
            self.panel = 0;
        }
    }

    /// Draw on the frame itself again.
    pub fn flat(&mut self) {
        self.panel = 0;
    }

    /// **The panels glitching** (`crate::hud_static`: the HUD under a PPC;
    /// the owner: "momentary horizontal displacement of a few dozen rows of
    /// pixels together and some colour glitching to go with it"),
    /// `strength` `0` to `1`, a new pattern every [`GLITCH_BEAT`] ticks. On
    /// each turned panel (the side tables, the cards): up to three bands of
    /// 20 to 60 rows cut out and drawn again shifted sideways, by a few
    /// pixels when faint to [`GLITCH_JOLT`] at full strength, each tinted
    /// magenta or cyan by the strength and, past a third of it, split into a
    /// red and a blue ghost either side; the rest flickering; and up to
    /// [`GLITCH_STREAKS`] streaks of static across it. A band is drawn on a
    /// copy of its panel moved on the frame, while the panels last
    /// ([`MAX_PANELS`]). The frame's own plane (the reticle, the compass) is
    /// left still, so the aim never jumps.
    pub fn glitch(&mut self, strength: f32, tick: u32) {
        if strength <= 0.0 {
            return;
        }
        // An edit reaching back into the held ground.
        self.still = None;
        let hash = |a: u32, b: u32| -> f32 {
            let mut v = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
            v ^= v >> 15;
            v = v.wrapping_mul(0x2C1B_3C6D);
            v ^= v >> 12;
            v = v.wrapping_mul(0x297A_2D39);
            v ^= v >> 15;
            (v >> 8) as f32 / 16_777_216.0
        };
        let beat = tick / GLITCH_BEAT;
        // The turned panels with what they hold, largest first, so the
        // panels left for the bands' copies go to the big tables and cards.
        let mut turned: Vec<(usize, [f32; 4])> = (1..self.panels.len())
            .filter_map(|panel| {
                let p = panel as u32;
                let mut extent = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for instance in self.instances.iter().filter(|i| i.panel == p) {
                    let q = instance.quad;
                    extent = [
                        extent[0].min(q[0]),
                        extent[1].min(q[1]),
                        extent[2].max(q[2]),
                        extent[3].max(q[3]),
                    ];
                }
                (extent[0] <= extent[2]).then_some((panel, extent))
            })
            .collect();
        let area = |e: &[f32; 4]| (e[2] - e[0]) * (e[3] - e[1]);
        turned.sort_by(|a, b| area(&b.1).total_cmp(&area(&a.1)));
        for (panel, extent) in turned {
            let p = panel as u32;
            let r = |channel: u32| hash(beat ^ p << 20, channel);
            // The rest flickering.
            let flicker = 1.0 - strength * 0.35 * r(1);
            for instance in self.instances.iter_mut().filter(|i| i.panel == p) {
                instance.colour[3] = (f32::from(instance.colour[3]) * flicker).round() as u8;
            }
            // The bands, more and further the stronger.
            let bands = if r(2) < strength.sqrt() {
                1 + (strength * 2.99 * r(3)) as u32
            } else {
                0
            };
            let height = extent[3] - extent[1];
            for band in 0..bands {
                let s = |channel: u32| hash(beat ^ p << 20 ^ (band + 1) << 12, channel);
                let tall = (20.0 + 40.0 * s(1)).min(height);
                let y0 = extent[1] + s(2) * (height - tall).max(0.0);
                let y1 = y0 + tall;
                let side = if s(3) < 0.5 { -1.0 } else { 1.0 };
                let dx = side * (2.0 + GLITCH_JOLT * strength * strength * (0.5 + 0.5 * s(4)));
                // A band's colour repainted from its brightness: magenta,
                // cyan, or left; its ghosts red and blue.
                let hue = match (s(5) * 3.0) as u32 {
                    0 => Some([1.0, 0.35, 1.0]),
                    1 => Some([0.3, 1.0, 1.0]),
                    _ => None,
                };
                let mut copies = vec![(dx, hue, 1.0)];
                if strength > 0.33 {
                    let split = 2.0 + 5.0 * strength;
                    copies.push((dx + split, Some([1.0, 0.2, 0.2]), 0.55));
                    copies.push((dx - split, Some([0.25, 0.45, 1.0]), 0.55));
                }
                // A copy of the panel moved on the frame for each.
                let mut onto = Vec::new();
                for (shift, hue, alpha) in copies {
                    if self.panels.len() >= MAX_PANELS {
                        break;
                    }
                    let mut m = self.panels[panel].forward;
                    m[0] += shift * m[6];
                    m[1] += shift * m[7];
                    m[2] += shift * m[8];
                    if let Some(inverse) = invert(&m) {
                        self.panels.push(Panel {
                            forward: m,
                            inverse,
                        });
                        onto.push(((self.panels.len() - 1) as u32, shift, hue, alpha));
                    }
                }
                if onto.is_empty() {
                    continue;
                }
                // The band cut out of the panel's instances, the rest kept
                // above and below it.
                let mut cut = Vec::new();
                let mut kept = Vec::with_capacity(self.instances.len());
                for instance in self.instances.drain(..) {
                    if instance.panel != p || instance.quad[3] <= y0 || instance.quad[1] >= y1 {
                        kept.push(instance);
                        continue;
                    }
                    if instance.quad[1] < y0 {
                        let mut above = instance;
                        above.quad[3] = y0;
                        kept.push(above);
                    }
                    if instance.quad[3] > y1 {
                        let mut below = instance;
                        below.quad[1] = y1;
                        kept.push(below);
                    }
                    let mut within = instance;
                    within.quad[1] = within.quad[1].max(y0);
                    within.quad[3] = within.quad[3].min(y1);
                    cut.push(within);
                }
                self.instances = kept;
                let blend = strength.min(1.0);
                for (index, shift, hue, alpha) in onto {
                    for instance in &cut {
                        let mut moved = *instance;
                        moved.panel = index;
                        moved.quad[0] += shift;
                        moved.quad[2] += shift;
                        if let Some(hue) = hue {
                            let bright = moved.colour[..3]
                                .iter()
                                .copied()
                                .max()
                                .map_or(0.0, f32::from);
                            for (channel, tone) in moved.colour.iter_mut().zip(hue) {
                                let was = f32::from(*channel);
                                *channel =
                                    (was + (bright * tone - was) * blend).clamp(0.0, 255.0) as u8;
                            }
                        }
                        moved.colour[3] = (f32::from(moved.colour[3]) * alpha).round() as u8;
                        self.instances.push(moved);
                    }
                }
            }
            // The static: streaks across the plane, on its own coordinates.
            let Panel { forward, inverse } = self.panels[panel];
            let corners = [
                [extent[0], extent[1]],
                [extent[2], extent[1]],
                [extent[2], extent[3]],
                [extent[0], extent[3]],
            ]
            .map(|c| apply(&inverse, c));
            let low = |i: usize| corners.iter().map(|c| c[i]).fold(f32::MAX, f32::min);
            let high = |i: usize| corners.iter().map(|c| c[i]).fold(f32::MIN, f32::max);
            let plane = [low(0), low(1), high(0), high(1)];
            let (wide, tall) = (plane[2] - plane[0], plane[3] - plane[1]);
            let streaks = (strength * GLITCH_STREAKS).round() as u32;
            for k in 0..streaks {
                let s = |channel: u32| hash(beat ^ p << 20 ^ k << 8, 40 + channel);
                let y = plane[1] + s(1) * tall;
                let x0 = plane[0] + s(2) * wide * 0.6;
                let rect = [x0, y, x0 + wide * (0.15 + 0.5 * s(3)), y + 1.0 + 1.5 * s(4)];
                let ends = [
                    [rect[0], rect[1]],
                    [rect[2], rect[1]],
                    [rect[2], rect[3]],
                    [rect[0], rect[3]],
                ]
                .map(|c| apply(&forward, c));
                let quad = [
                    ends.iter().map(|c| c[0]).fold(f32::MAX, f32::min) - 1.0,
                    ends.iter().map(|c| c[1]).fold(f32::MAX, f32::min) - 1.0,
                    ends.iter().map(|c| c[0]).fold(f32::MIN, f32::max) + 1.0,
                    ends.iter().map(|c| c[1]).fold(f32::MIN, f32::max) + 1.0,
                ];
                if quad.iter().all(|v| v.is_finite()) {
                    self.instances.push(Instance {
                        quad,
                        p: [rect[0], rect[1], rect[2], rect[3], 0.0, 0.0, 0.0, 0.0],
                        kind: RECT,
                        colour: [200, 255, 215, (60.0 + 140.0 * strength * s(5)) as u8],
                        panel: p,
                    });
                }
            }
        }
    }

    /// Narrow the clip to a rectangle of the frame `[x0, y0, x1, y1]`,
    /// until [`Self::pop_clip`].
    pub fn push_clip(&mut self, rect: [f32; 4]) {
        let c = self.clip();
        self.clips.push([
            rect[0].max(c[0]),
            rect[1].max(c[1]),
            rect[2].min(c[2]),
            rect[3].min(c[3]),
        ]);
    }

    pub fn pop_clip(&mut self) {
        if self.clips.len() > 1 {
            self.clips.pop();
        }
    }

    fn clip(&self) -> [f32; 4] {
        *self.clips.last().unwrap()
    }

    /// **Where the instances drawn from here on begin** (E9): a mark for
    /// [`Self::bounds_since`] and the edits after it, which work on what an
    /// element drew without its drawing knowing (an element opening like a
    /// tube is its instances clipped).
    #[must_use]
    pub fn mark(&self) -> usize {
        self.instances.len()
    }

    /// The frame's rectangle round every instance since `mark`.
    #[must_use]
    pub fn bounds_since(&self, mark: usize) -> Option<[f32; 4]> {
        self.instances.get(mark..)?.iter().fold(None, |b, i| {
            let q = i.quad;
            Some(b.map_or(q, |b: [f32; 4]| {
                [
                    b[0].min(q[0]),
                    b[1].min(q[1]),
                    b[2].max(q[2]),
                    b[3].max(q[3]),
                ]
            }))
        })
    }

    /// Every instance since `mark` clipped to `rect` on the frame, one left
    /// with nothing dropped.
    pub fn clip_since(&mut self, mark: usize, rect: [f32; 4]) {
        self.edited_from(mark);
        let mut kept = self.instances.split_off(mark.min(self.instances.len()));
        kept.retain_mut(|i| {
            i.quad = [
                i.quad[0].max(rect[0].floor()),
                i.quad[1].max(rect[1].floor()),
                i.quad[2].min(rect[2].ceil()),
                i.quad[3].min(rect[3].ceil()),
            ];
            i.quad[2] > i.quad[0] && i.quad[3] > i.quad[1]
        });
        self.instances.extend(kept);
    }

    /// Every instance since `mark` at `k` of its alpha.
    pub fn fade_since(&mut self, mark: usize, k: f32) {
        self.edited_from(mark);
        for i in self.instances.iter_mut().skip(mark) {
            i.colour[3] = (f32::from(i.colour[3]) * k.clamp(0.0, 1.0)).round() as u8;
        }
    }

    /// **Everything drawn since `mark` moved `dx` across the frame**, whole:
    /// each plane it was drawn on taken over by one shifted with it, so
    /// what is drawn on a plane moves with its rectangle. Past
    /// [`MAX_PANELS`] it stays where it is.
    pub fn shift_since(&mut self, mark: usize, dx: f32) {
        if dx == 0.0 || mark >= self.instances.len() {
            return;
        }
        self.edited_from(mark);
        let mut used: Vec<u32> = self.instances[mark..].iter().map(|i| i.panel).collect();
        used.sort_unstable();
        used.dedup();
        if self.panels.len() + used.len() > MAX_PANELS {
            return;
        }
        let mut moved = Vec::with_capacity(used.len());
        for old in used {
            let p = self.panels[old as usize];
            // The frame's shift after the plane's own: its first row takes
            // `dx` of its third.
            let mut forward = p.forward;
            for c in 0..3 {
                forward[c] += dx * forward[6 + c];
            }
            let Some(inverse) = invert(&forward) else {
                return;
            };
            self.panels.push(Panel { forward, inverse });
            moved.push((old, (self.panels.len() - 1) as u32));
        }
        for i in &mut self.instances[mark..] {
            if let Some((_, new)) = moved.iter().find(|(old, _)| *old == i.panel) {
                i.panel = *new;
            }
            i.quad[0] += dx;
            i.quad[2] += dx;
        }
    }

    /// **Two drawings of the same thing blended by their alpha**: the one
    /// from `old` to `new` and the one from `new` on, instance for instance,
    /// each of the second's alphas taken `k` of the way from the first's to
    /// its own, and the first dropped. Where the two do not pair up (a
    /// different count) the second stands as drawn.
    pub fn blend_alpha(&mut self, old: usize, new: usize, k: f32) {
        self.edited_from(old);
        let k = k.clamp(0.0, 1.0);
        if self.instances.len() - new == new - old {
            for i in 0..new - old {
                let a = f32::from(self.instances[old + i].colour[3]);
                let b = &mut self.instances[new + i].colour[3];
                *b = (a + (f32::from(*b) - a) * k).round() as u8;
            }
        }
        self.instances.drain(old..new);
    }

    /// Every instance since `mark` turned `k` of the way to `to`'s colour,
    /// its own alpha kept.
    pub fn tint_since(&mut self, mark: usize, to: Colour, k: f32) {
        self.edited_from(mark);
        let k = k.clamp(0.0, 1.0);
        for i in self.instances.iter_mut().skip(mark) {
            for (channel, &target) in i.colour.iter_mut().zip(&to).take(3) {
                let (a, b) = (f32::from(*channel), f32::from(target));
                *channel = (a + (b - a) * k).round() as u8;
            }
        }
    }

    /// Every instance since `mark` dropped.
    pub fn drop_since(&mut self, mark: usize) {
        self.edited_from(mark);
        self.instances.truncate(mark);
    }

    /// Record an instance over `bounds` (on its panel's plane), projected
    /// onto the frame and clipped to whole pixels.
    fn put(&mut self, bounds: [f32; 4], p: [f32; 8], kind: u32, colour: Colour) {
        if colour[3] == 0 {
            return;
        }
        if let Some(quad) = self.quad_of(bounds) {
            self.instances.push(Instance {
                quad,
                p,
                kind,
                colour,
                panel: self.panel,
            });
        }
    }

    /// **[`Self::put`] with its quad cut** (K8, [`Self::trim`]): the quad
    /// it would fill cut into rows `tile` pixels tall and each row into
    /// tiles `tile` wide, a tile kept where `keep` (its box on the frame)
    /// says the shape may cover a pixel of it, each row's runs of kept
    /// tiles an instance of the same shape. The tiles share whole pixels'
    /// edges, so each pixel the quad held lies in one kept tile or none. A
    /// quad no more than two tiles either way is kept whole.
    fn put_cut(
        &mut self,
        bounds: [f32; 4],
        p: [f32; 8],
        kind: u32,
        colour: Colour,
        tile: f32,
        keep: impl Fn([f32; 4]) -> bool,
    ) {
        if colour[3] == 0 {
            return;
        }
        let Some(q) = self.quad_of(bounds) else {
            return;
        };
        let panel = self.panel;
        let mut push = |quad: [f32; 4]| {
            self.instances.push(Instance {
                quad,
                p,
                kind,
                colour,
                panel,
            });
        };
        if q[2] - q[0] <= 2.0 * tile && q[3] - q[1] <= 2.0 * tile {
            push(q);
            return;
        }
        let mut y = q[1];
        while y < q[3] {
            let y1 = (y + tile).min(q[3]);
            let mut run: Option<f32> = None;
            let mut x = q[0];
            while x < q[2] {
                let x1 = (x + tile).min(q[2]);
                if keep([x, y, x1, y1]) {
                    run.get_or_insert(x);
                } else if let Some(x0) = run.take() {
                    push([x0, y, x, y1]);
                }
                x = x1;
            }
            if let Some(x0) = run {
                push([x0, y, q[2], y1]);
            }
            y = y1;
        }
    }

    /// The quad [`Self::put`] fills for `bounds` on the present plane: its
    /// extent on the frame, clipped to whole pixels; `None` where nothing
    /// is left.
    fn quad_of(&self, bounds: [f32; 4]) -> Option<[f32; 4]> {
        let on_frame = if self.panel == 0 {
            bounds
        } else {
            // The plane's bounds projected: their corners' extent on the
            // frame, and a pixel for the antialiased edge.
            let m = self.panels[self.panel as usize].forward;
            let corners = [
                [bounds[0], bounds[1]],
                [bounds[2], bounds[1]],
                [bounds[2], bounds[3]],
                [bounds[0], bounds[3]],
            ]
            .map(|c| apply(&m, c));
            let xs = corners.map(|c| c[0]);
            let ys = corners.map(|c| c[1]);
            let min = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
            let max = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
            [min(xs) - 1.0, min(ys) - 1.0, max(xs) + 1.0, max(ys) + 1.0]
        };
        if on_frame.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let c = self.clip();
        let quad = [
            on_frame[0].max(c[0]).floor().max(0.0),
            on_frame[1].max(c[1]).floor().max(0.0),
            on_frame[2].min(c[2]).ceil().min(c[2].ceil()),
            on_frame[3].min(c[3]).ceil().min(c[3].ceil()),
        ];
        (quad[2] > quad[0] && quad[3] > quad[1]).then_some(quad)
    }

    /// Whether this shape's quad is cut ([`Self::trim`]): on a flat panel
    /// (the first, or one entered as [`Panel::FLAT`]), where a pixel spans
    /// a unit of the plane.
    fn cutting(&self) -> bool {
        self.trim
            && self
                .panels
                .get(self.panel as usize)
                .is_some_and(|p| *p == Panel::FLAT)
    }

    /// A straight line `width` wide with round ends.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, colour: Colour) {
        let r = width / 2.0 + 1.0;
        let bounds = [
            a[0].min(b[0]) - r,
            a[1].min(b[1]) - r,
            a[0].max(b[0]) + r,
            a[1].max(b[1]) + r,
        ];
        let p = [a[0], a[1], b[0], b[1], width, 0.0, 0.0, 0.0];
        if self.cutting() {
            // A tile is kept where its middle stands within the line's
            // reach and half the tile's diagonal of the segment.
            let reach = width.max(1.0) / 2.0 + TRIM_REACH;
            self.put_cut(bounds, p, SEGMENT, colour, TRIM_TILE, |t| {
                let middle = [(t[0] + t[2]) / 2.0, (t[1] + t[3]) / 2.0];
                let half = (t[2] - t[0]).hypot(t[3] - t[1]) / 2.0;
                segment_distance(middle, a, b) <= reach + half
            });
        } else {
            self.put(bounds, p, SEGMENT, colour);
        }
    }

    /// Lines through `points`, and back to the first when `closed`.
    pub fn polyline(&mut self, points: &[[f32; 2]], width: f32, colour: Colour, closed: bool) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], width, colour);
        }
        if closed && points.len() > 2 {
            self.line(points[points.len() - 1], points[0], width, colour);
        }
    }

    /// An arc of a ring `width` wide about `centre`, from `start` through
    /// `sweep` (radians clockwise from twelve o'clock), round ended; a
    /// sweep of a whole turn or more is the ring.
    pub fn arc(
        &mut self,
        centre: [f32; 2],
        radius: f32,
        width: f32,
        start: f32,
        sweep: f32,
        colour: Colour,
    ) {
        let r = radius + width / 2.0 + 1.0;
        let bounds = [centre[0] - r, centre[1] - r, centre[0] + r, centre[1] + r];
        let p = [centre[0], centre[1], radius, width, start, sweep, 0.0, 0.0];
        if self.cutting() {
            // A tile is kept where it reaches the ring's band; a part arc's
            // round ends stand on the circle, so within the band too.
            let reach = width.max(1.0) / 2.0 + TRIM_REACH;
            let (inner, outer) = ((radius - reach).max(0.0), radius + reach);
            self.put_cut(bounds, p, ARC, colour, TRIM_TILE, |t| {
                let (near, far) = box_reach(t, centre);
                near <= outer && far >= inner
            });
        } else {
            self.put(bounds, p, ARC, colour);
        }
    }

    /// A ring.
    pub fn circle(&mut self, centre: [f32; 2], radius: f32, width: f32, colour: Colour) {
        self.arc(centre, radius, width, 0.0, std::f32::consts::TAU, colour);
    }

    /// A filled disc.
    pub fn disc(&mut self, centre: [f32; 2], radius: f32, colour: Colour) {
        let r = radius + 1.0;
        self.put(
            [centre[0] - r, centre[1] - r, centre[0] + r, centre[1] + r],
            [centre[0], centre[1], radius, 0.0, 0.0, 0.0, 0.0, 0.0],
            DISC,
            colour,
        );
    }

    /// A filled rectangle `[x0, y0, x1, y1]`, its corners rounded by
    /// `radius`.
    pub fn fill_rect(&mut self, rect: [f32; 4], radius: f32, colour: Colour) {
        self.put(
            [rect[0] - 1.0, rect[1] - 1.0, rect[2] + 1.0, rect[3] + 1.0],
            [rect[0], rect[1], rect[2], rect[3], radius, 0.0, 0.0, 0.0],
            RECT,
            colour,
        );
    }

    /// A rectangle's outline, `width` wide inside its edge.
    pub fn stroke_rect(&mut self, rect: [f32; 4], width: f32, radius: f32, colour: Colour) {
        let bounds = [rect[0] - 1.0, rect[1] - 1.0, rect[2] + 1.0, rect[3] + 1.0];
        let stroke = width.max(0.01);
        let p = [rect[0], rect[1], rect[2], rect[3], radius, stroke, 0.0, 0.0];
        if self.cutting() {
            // A pixel deeper inside than the stroke, the corners' rounding
            // and the reach is covered by none: a tile wholly in there is
            // left out.
            let inset = stroke + radius.max(0.0) + TRIM_REACH;
            let inner = [
                rect[0] + inset,
                rect[1] + inset,
                rect[2] - inset,
                rect[3] - inset,
            ];
            self.put_cut(bounds, p, RECT, colour, TRIM_TILE, |t| {
                !(t[0] >= inner[0] && t[1] >= inner[1] && t[2] <= inner[2] && t[3] <= inner[3])
            });
        } else {
            self.put(bounds, p, RECT, colour);
        }
    }

    /// A filled convex quad, its corners in either winding.
    pub fn convex(&mut self, corners: [[f32; 2]; 4], colour: Colour) {
        let xs = corners.map(|c| c[0]);
        let ys = corners.map(|c| c[1]);
        let min = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
        let max = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
        let [a, b, c, d] = corners;
        self.put(
            [min(xs) - 1.0, min(ys) - 1.0, max(xs) + 1.0, max(ys) + 1.0],
            [a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]],
            CONVEX,
            colour,
        );
    }

    /// **An annular sector** ([`SECTOR`]) about `centre`, from `inner` to
    /// `outer`, centred on `mid` (radians clockwise from twelve o'clock) and
    /// `half` either side of it, each straight side `gap` inside its radius
    /// (half the gap between neighbours); filled, or with `stroke` > 0 a
    /// line that wide along its outline. `half` under a quarter turn.
    #[allow(clippy::too_many_arguments)]
    pub fn sector(
        &mut self,
        centre: [f32; 2],
        inner: f32,
        outer: f32,
        mid: f32,
        half: f32,
        gap: f32,
        stroke: f32,
        colour: Colour,
    ) {
        // The bounds from the outer arc's points and the inner corners.
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut take = |r: f32, a: f32| {
            let p = [centre[0] + r * a.sin(), centre[1] - r * a.cos()];
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        };
        for k in 0..=12 {
            #[allow(clippy::cast_precision_loss)]
            take(outer, mid - half + 2.0 * half * k as f32 / 12.0);
        }
        take(inner, mid - half);
        take(inner, mid + half);
        let r = stroke / 2.0 + 2.0;
        self.put(
            [b[0] - r, b[1] - r, b[2] + r, b[3] + r],
            [centre[0], centre[1], inner, outer, mid, half, gap, stroke],
            SECTOR,
            colour,
        );
    }

    /// A filled triangle.
    pub fn triangle(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], colour: Colour) {
        self.convex([a, b, c, c], colour);
    }

    /// **A line of text** at `size` pixels, its baseline through `at` and
    /// standing as `align` says against it. Returns its width.
    pub fn text(
        &mut self,
        at: [f32; 2],
        size: f32,
        text: &str,
        colour: Colour,
        align: Align,
    ) -> f32 {
        let line = self.lay(size, text);
        self.text_laid(at, size, &line, colour, align)
    }

    /// **A line laid out** at `size` pixels: its width, and each glyph with
    /// the kerning before it (none for the first) and its advance.
    fn lay(&self, size: f32, text: &str) -> Laid {
        let mut glyphs = Vec::with_capacity(text.len());
        let width = self.atlas.layout(size, text, |id, kern, advance| {
            glyphs.push((id, kern, advance));
        });
        Laid { width, glyphs }
    }

    /// **A line laid out ([`Self::lay`]) put down** as [`Self::text`] puts
    /// it. Returns its width.
    fn text_laid(
        &mut self,
        at: [f32; 2],
        size: f32,
        line: &Laid,
        colour: Colour,
        align: Align,
    ) -> f32 {
        let width = line.width;
        let mut x = match align {
            Align::Left => at[0],
            Align::Centre => at[0] - width / 2.0,
            Align::Right => at[0] - width,
        };
        let baseline = at[1].round();
        // **On a plane, a glyph is rasterised at the size it stands on the
        // frame**, across and down, from the plane's scale where the words
        // start, **with its pen's own fraction of a pixel** (to a quarter),
        // and placed with its corner on a whole pixel of the frame: so its
        // texels are the frame's pixels, as flat words' are, and not a
        // smaller bitmap stretched and resampled onto them; and a line keeps
        // one baseline, where snapping each glyph whole stepped them up and
        // down a slanted line (the owner, 2026-09-29).
        let stretch = self.pixels_per_unit(at);
        let sized = [size * stretch[0], size * stretch[1]];
        // The texel's size on the plane, from the size it is rasterised
        // at.
        let texel = [
            size / (GlyphAtlas::key(sized[0]) as f32 / 2.0),
            size / (GlyphAtlas::key(sized[1]) as f32 / 2.0),
        ];
        for &(id, kern, advance) in &line.glyphs {
            if let Some(kern) = kern {
                x += kern;
            }
            if self.panel == 0 {
                let (whole, quarter) = quartered(x);
                if let Some(slot) = self.atlas.slot(id, sized, [quarter, 0]) {
                    let corner = [whole + slot.left as f32, baseline + slot.top as f32];
                    self.glyph(corner, &slot, texel, colour);
                }
            } else {
                // The pen on the frame, its whole pixel and its fraction each
                // way: down is what a slanted line's glyphs differ by.
                let panel = self.panels[self.panel as usize];
                let pen = apply(&panel.forward, [x, at[1]]);
                if pen.iter().all(|v| v.is_finite()) {
                    let (across, down) = (quartered(pen[0]), quartered(pen[1]));
                    let whole = [across.0, down.0];
                    if let Some(slot) = self.atlas.slot(id, sized, [across.1, down.1]) {
                        let on_frame = [whole[0] + slot.left as f32, whole[1] + slot.top as f32];
                        let corner = apply(&panel.inverse, on_frame);
                        self.glyph(corner, &slot, texel, colour);
                    }
                }
            }
            x += advance;
        }
        width
    }

    /// **An image**: the coverage mask `texels` (`size` texels, rows
    /// first, cached in the atlas under `key`), a texel a unit of the plane,
    /// its top left at `at`, in `colour`.
    pub fn image(&mut self, at: [f32; 2], key: u64, size: [u32; 2], texels: &[u8], colour: Colour) {
        self.image_scaled(at, key, size, texels, 1.0, colour);
    }

    /// **An image a texel `texel` units of the plane across and down**, its
    /// top left at `at` put on a whole pixel of the frame: for a mask built
    /// at the frame's own density there, so it draws texel for pixel.
    pub fn image_scaled(
        &mut self,
        at: [f32; 2],
        key: u64,
        size: [u32; 2],
        texels: &[u8],
        texel: f32,
        colour: Colour,
    ) {
        let Some(slot) = self.atlas.image(key, size, texels) else {
            return;
        };
        let corner = if self.panel == 0 {
            at
        } else {
            self.on_pixel(at)
        };
        self.glyph(corner, &slot, [texel, texel], colour);
    }

    /// **How many of the frame's pixels a unit of the present plane spans**
    /// at `at`, across and down: 1 flat.
    pub fn pixels_per_unit(&self, at: [f32; 2]) -> [f32; 2] {
        if self.panel == 0 {
            return [1.0, 1.0];
        }
        let m = &self.panels[self.panel as usize].forward;
        let o = apply(m, at);
        let across = apply(m, [at[0] + 1.0, at[1]]);
        let down = apply(m, [at[0], at[1] + 1.0]);
        let span = |p: [f32; 2]| length(p[0] - o[0], p[1] - o[1]).max(1e-3);
        [span(across), span(down)]
    }

    /// **A point of the present plane moved to where it lands on a whole
    /// pixel's corner of the frame**, so a bitmap placed there samples
    /// texel for pixel.
    fn on_pixel(&self, at: [f32; 2]) -> [f32; 2] {
        let panel = &self.panels[self.panel as usize];
        let on_frame = apply(&panel.forward, at);
        let snapped = [on_frame[0].round(), on_frame[1].round()];
        let back = apply(&panel.inverse, snapped);
        if back.iter().all(|v| v.is_finite()) {
            back
        } else {
            at
        }
    }

    /// A bitmap of the atlas at `corner` on the plane, `texel` units a
    /// texel across and down.
    fn glyph(&mut self, corner: [f32; 2], slot: &Slot, texel: [f32; 2], colour: Colour) {
        let (w, h) = (slot.w as f32, slot.h as f32);
        self.put(
            [
                corner[0],
                corner[1],
                corner[0] + w * texel[0],
                corner[1] + h * texel[1],
            ],
            [
                corner[0],
                corner[1],
                slot.x as f32,
                slot.y as f32,
                w,
                h,
                texel[0],
                texel[1],
            ],
            GLYPH,
            colour,
        );
    }

    /// **A line of text with a dark rim**, `width` pixels round every glyph,
    /// so words stay legible on a field as bright as they are (the owner's
    /// note on the lit annunciators, 2026-09-29): the text laid down in
    /// `rim` at sixteen places round a circle of `width`, then itself over
    /// them. Returns its width.
    #[allow(clippy::too_many_arguments)]
    pub fn text_rimmed(
        &mut self,
        at: [f32; 2],
        size: f32,
        text: &str,
        colour: Colour,
        rim: Colour,
        width: f32,
        align: Align,
    ) -> f32 {
        // On the flat frame each glyph's rim comes whole from the atlas
        // (item 17: the sixteen lines were 0.9 ms of the HUD's 1.3 a frame).
        // The rim from the atlas where its glyphs are drawn texel for pixel
        // (flat, at a size on a half pixel); elsewhere one rim can't follow
        // how each copy was sampled (a plane's mapping, a bitmap scaled to
        // its size: a cockpit screen's opaque rim read 30 levels apart), so
        // the copies stay, the line laid out once for all seventeen.
        let line = self.lay(size, text);
        #[allow(clippy::cast_precision_loss, clippy::float_cmp)]
        if self.panel == 0 && GlyphAtlas::key(size) as f32 / 2.0 == size {
            self.rim_line(at, size, &line, rim, width, align);
            return self.text_laid(at, size, &line, colour, align);
        }
        #[allow(clippy::cast_precision_loss)]
        for k in 0..RIM_COPIES {
            let a = k as f32 * std::f32::consts::TAU / RIM_COPIES as f32;
            let place = [at[0] + width * a.sin(), at[1] - width * a.cos()];
            self.text_laid(place, size, &line, rim, align);
        }
        self.text_laid(at, size, &line, colour, align)
    }

    /// **A line's rim on the flat frame**: each glyph's from the atlas
    /// ([`GlyphAtlas::rim`]), the glyphs placed as [`Self::text`] places
    /// them.
    fn rim_line(
        &mut self,
        at: [f32; 2],
        size: f32,
        line: &Laid,
        rim: Colour,
        width: f32,
        align: Align,
    ) {
        let mut x = match align {
            Align::Left => at[0],
            Align::Centre => at[0] - line.width / 2.0,
            Align::Right => at[0] - line.width,
        };
        let offsets = rim_offsets(at[1], width);
        let baseline = at[1].round();
        #[allow(clippy::cast_precision_loss)]
        let texel = [size / (GlyphAtlas::key(size) as f32 / 2.0); 2];
        for &(id, kern, advance) in &line.glyphs {
            if let Some(k) = kern {
                x += k;
            }
            let (whole, _) = quartered(x);
            let copies = rim_copies(x, whole, &offsets);
            if let Some(slot) = self.atlas.rim(id, [size, size], copies, rim[3]) {
                #[allow(clippy::cast_precision_loss)]
                let corner = [whole + slot.left as f32, baseline + slot.top as f32];
                self.glyph(corner, &slot, texel, [rim[0], rim[1], rim[2], 255]);
            }
            x += advance;
        }
    }

    /// A line of text centred on `centre`, up and down as well as across.
    pub fn text_centred(&mut self, centre: [f32; 2], size: f32, text: &str, colour: Colour) -> f32 {
        let rise = self.atlas.cap_height(size);
        self.text(
            [centre[0], centre[1] + rise / 2.0],
            size,
            text,
            colour,
            Align::Centre,
        )
    }
}

// ------------------------------------------------------------ coverage

/// **How far `v` (from the centre) stands outside a [`SECTOR`]**, negative
/// inside: the larger of the band's two radii's and the two straight
/// sides', each side's line through the centre moved `p[6]` inward.
fn sector_distance(v: [f32; 2], p: [f32; 8]) -> f32 {
    let (inner, outer, mid, half, gap) = (p[2], p[3], p[4], p[5], p[6]);
    let r = length(v[0], v[1]);
    let radial = (inner - r).max(r - outer);
    // The way the angle grows (clockwise) at an angle `a` is (cos, sin).
    let (a, b) = (mid - half, mid + half);
    let first = gap - (v[0] * a.cos() + v[1] * a.sin());
    let second = gap + (v[0] * b.cos() + v[1] * b.sin());
    radial.max(first).max(second)
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// How far `q` is from the segment `a`..`b`.
fn segment_distance(q: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (px, py) = (q[0] - a[0], q[1] - a[1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let along = dx * dx + dy * dy;
    let t = if along > 0.0 {
        clamp01((px * dx + py * dy) / along)
    } else {
        0.0
    };
    length(px - dx * t, py - dy * t)
}

/// An atlas texel, 0 outside it.
fn texel(atlas: &[u8], x: i32, y: i32) -> f32 {
    if x < 0 || y < 0 || x >= ATLAS_SIDE as i32 || y >= ATLAS_SIDE as i32 {
        return 0.0;
    }
    f32::from(atlas[(y as u32 * ATLAS_SIDE + x as u32) as usize]) / 255.0
}

/// **How much of the pixel centred on `q` (the frame's) a shape covers**,
/// `0..=1`. The pixel is taken onto the shape's plane by its panel's
/// inverse, with `f`, the plane's length a pixel spans there (1 flat), and
/// each shape's distance there is in those units. A glyph's is its atlas
/// sampled bilinearly, texel for texel when flat. The shader's `coverage`
/// is this, line for line.
#[must_use]
pub fn coverage(i: &Instance, q: [f32; 2], atlas: &[u8], panels: &[Panel]) -> f32 {
    let inverse = panels
        .get(i.panel as usize)
        .map_or(Panel::FLAT.inverse, |p| p.inverse);
    let at = apply(&inverse, q);
    let across = apply(&inverse, [q[0] + 1.0, q[1]]);
    let down = apply(&inverse, [q[0], q[1] + 1.0]);
    let f = (length(across[0] - at[0], across[1] - at[1])
        * length(down[0] - at[0], down[1] - at[1]))
    .sqrt()
    .max(1e-6);
    let q = at;
    let p = i.p;
    match i.kind {
        SEGMENT => {
            let d = segment_distance(q, [p[0], p[1]], [p[2], p[3]]);
            let w = p[4];
            clamp01(0.5 + (w.max(f) / 2.0 - d) / f) * (w / f).min(1.0)
        }
        ARC => {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let (radius, width, start, sweep) = (p[2], p[3], p[4], p[5]);
            let ring = (length(dx, dy) - radius).abs();
            let d = if sweep >= std::f32::consts::TAU {
                ring
            } else {
                let angle = dx.atan2(-dy);
                let raw = angle - start;
                let along = raw - std::f32::consts::TAU * (raw / std::f32::consts::TAU).floor();
                if along <= sweep {
                    ring
                } else {
                    let end = start + sweep;
                    let at = |a: f32| [p[0] + radius * a.sin(), p[1] - radius * a.cos()];
                    let (s, e) = (at(start), at(end));
                    length(q[0] - s[0], q[1] - s[1]).min(length(q[0] - e[0], q[1] - e[1]))
                }
            };
            clamp01(0.5 + (width.max(f) / 2.0 - d) / f) * (width / f).min(1.0)
        }
        DISC => clamp01(0.5 + (p[2] - length(q[0] - p[0], q[1] - p[1])) / f),
        RECT => {
            let (cx, cy) = ((p[0] + p[2]) / 2.0, (p[1] + p[3]) / 2.0);
            let (hx, hy) = ((p[2] - p[0]) / 2.0, (p[3] - p[1]) / 2.0);
            let r = p[4].min(hx).min(hy).max(0.0);
            let (ex, ey) = ((q[0] - cx).abs() - hx + r, (q[1] - cy).abs() - hy + r);
            let sdf = length(ex.max(0.0), ey.max(0.0)) + ex.max(ey).min(0.0) - r;
            let stroke = p[5];
            if stroke > 0.0 {
                clamp01(0.5 - ((sdf + stroke / 2.0).abs() - stroke / 2.0) / f)
            } else {
                clamp01(0.5 - sdf / f)
            }
        }
        CONVEX => {
            let c = [[p[0], p[1]], [p[2], p[3]], [p[4], p[5]], [p[6], p[7]]];
            // The winding, so each edge's outward side is known.
            let mut area = 0.0;
            for k in 0..4 {
                let (a, b) = (c[k], c[(k + 1) % 4]);
                area += a[0] * b[1] - b[0] * a[1];
            }
            let sign = if area < 0.0 { -1.0 } else { 1.0 };
            let mut sdf = f32::MIN;
            for k in 0..4 {
                let (a, b) = (c[k], c[(k + 1) % 4]);
                let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
                let l = length(ex, ey);
                if l < 1e-4 {
                    continue;
                }
                let (nx, ny) = (ey / l * sign, -ex / l * sign);
                sdf = sdf.max((q[0] - a[0]) * nx + (q[1] - a[1]) * ny);
            }
            clamp01(0.5 - sdf / f)
        }
        SECTOR => {
            let sdf = sector_distance([q[0] - p[0], q[1] - p[1]], p);
            if p[7] > 0.0 {
                clamp01(0.5 - (sdf.abs() - p[7] / 2.0) / f)
            } else {
                clamp01(0.5 - sdf / f)
            }
        }
        GLYPH => {
            // Onto the bitmap, a texel `p[6]` by `p[7]` units of the plane
            // (a unit where they are unset), and bilinearly between its
            // texels (their centres at the halves), kept within the
            // glyph's own.
            let unit = if p[6] > 0.0 { [p[6], p[7]] } else { [1.0, 1.0] };
            let (lx, ly) = ((q[0] - p[0]) / unit[0], (q[1] - p[1]) / unit[1]);
            if lx < -1.0 || ly < -1.0 || lx > p[4] + 1.0 || ly > p[5] + 1.0 {
                return 0.0;
            }
            let (tx, ty) = (lx - 0.5, ly - 0.5);
            let (x0, y0) = (tx.floor(), ty.floor());
            let (fx, fy) = (tx - x0, ty - y0);
            let inside = |x: f32, y: f32| x >= 0.0 && y >= 0.0 && x < p[4] && y < p[5];
            let sample = |x: f32, y: f32| {
                if inside(x, y) {
                    texel(atlas, p[2] as i32 + x as i32, p[3] as i32 + y as i32)
                } else {
                    0.0
                }
            };
            let top = sample(x0, y0) * (1.0 - fx) + sample(x0 + 1.0, y0) * fx;
            let bottom = sample(x0, y0 + 1.0) * (1.0 - fx) + sample(x0 + 1.0, y0 + 1.0) * fx;
            top * (1.0 - fy) + bottom * fy
        }
        _ => 0.0,
    }
}

/// **The instances drawn on the CPU** into `target`, `width` pixels a row:
/// each pixel of each quad, its coverage by [`coverage`], the colour blended
/// over it premultiplied, source over, in bytes. An opaque frame and a
/// transparent layer take the same law.
pub fn rasterise(
    instances: &[Instance],
    atlas: &[u8],
    panels: &[Panel],
    target: &mut [[u8; 4]],
    width: u32,
) {
    let height = target.len() as u32 / width.max(1);
    for i in instances {
        let (x0, y0) = (i.quad[0].max(0.0) as u32, i.quad[1].max(0.0) as u32);
        let (x1, y1) = (
            (i.quad[2] as u32).min(width),
            (i.quad[3] as u32).min(height),
        );
        let s = i.colour.map(|c| f32::from(c) / 255.0);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = coverage(i, [x as f32 + 0.5, y as f32 + 0.5], atlas, panels);
                if c <= 0.0 {
                    continue;
                }
                let a = s[3] * c;
                let d = &mut target[(y * width + x) as usize];
                for k in 0..3 {
                    let v = s[k] * a + f32::from(d[k]) / 255.0 * (1.0 - a);
                    d[k] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
                }
                let v = a + f32::from(d[3]) / 255.0 * (1.0 - a);
                d[3] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// **The review sheet** (step E1): every shape at several sizes and
/// angles, clips, text from 10 to 48 pixels, and a panel turned in 3D with
/// shapes and text on it, on 760 by 1100. The headless test draws it on
/// both backends.
pub fn sheet(canvas: &mut Canvas<'_>) {
    const GREEN: Colour = [80, 255, 120, 255];
    const AMBER: Colour = [255, 176, 32, 255];
    const RED: Colour = [255, 60, 48, 255];
    const DIM: Colour = [60, 200, 100, 110];
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    canvas.fill_rect([0.0, 0.0, w, h], 0.0, [8, 14, 12, 255]);
    let mut y = 40.0;
    canvas.text([20.0, y], 22.0, "INSTRUMENT CANVAS  E1", GREEN, Align::Left);
    y += 20.0;
    // Lines: widths across, a fan of angles.
    for (k, width) in [0.5f32, 1.0, 1.5, 2.0, 3.0, 6.0].into_iter().enumerate() {
        let x = 30.0 + k as f32 * 110.0;
        for a in 0..8 {
            let t = a as f32 * std::f32::consts::PI / 8.0;
            let c = [x + 45.0, y + 50.0];
            canvas.line(
                c,
                [c[0] + 44.0 * t.cos(), c[1] - 44.0 * t.sin()],
                width,
                GREEN,
            );
        }
        canvas.text(
            [x + 45.0, y + 112.0],
            14.0,
            &format!("{width} PX"),
            DIM,
            Align::Centre,
        );
    }
    y += 130.0;
    // Arcs, rings and discs.
    for (k, (sweep, width)) in [(1.0f32, 2.0f32), (2.5, 3.0), (4.7, 8.0), (6.3, 1.5)]
        .into_iter()
        .enumerate()
    {
        let c = [80.0 + k as f32 * 150.0, y + 60.0];
        canvas.arc(
            c,
            50.0,
            width,
            -sweep / 2.0,
            sweep,
            [AMBER, GREEN, RED, GREEN][k],
        );
    }
    canvas.disc([690.0, y + 60.0], 30.0, AMBER);
    canvas.disc([690.0, y + 60.0], 12.0, [8, 14, 12, 255]);
    y += 140.0;
    // Rectangles: filled, rounded, stroked, translucent over each other.
    canvas.fill_rect([30.0, y, 150.0, y + 70.0], 0.0, [60, 255, 110, 60]);
    canvas.stroke_rect([30.0, y, 150.0, y + 70.0], 1.5, 0.0, GREEN);
    canvas.fill_rect([180.0, y, 300.0, y + 70.0], 14.0, AMBER);
    canvas.stroke_rect([330.0, y, 450.0, y + 70.0], 4.0, 10.0, RED);
    canvas.fill_rect([480.0, y + 10.0, 620.0, y + 60.0], 0.0, [255, 60, 48, 128]);
    canvas.fill_rect([540.0, y, 600.0, y + 70.0], 0.0, [80, 255, 120, 128]);
    y += 100.0;
    // Convex shapes: triangles pointing four ways, a quad.
    for k in 0..4 {
        let c = [60.0 + k as f32 * 80.0, y + 35.0];
        let t = k as f32 * std::f32::consts::FRAC_PI_2;
        let at = |a: f32, r: f32| [c[0] + r * (t + a).sin(), c[1] - r * (t + a).cos()];
        canvas.triangle(
            at(0.0, 28.0),
            at(2.4, 22.0),
            at(-2.4, 22.0),
            [RED, GREEN, AMBER, GREEN][k],
        );
    }
    canvas.convex(
        [
            [400.0, y],
            [470.0, y + 20.0],
            [450.0, y + 70.0],
            [380.0, y + 50.0],
        ],
        AMBER,
    );
    // A clip: a ring cut by a rectangle.
    canvas.push_clip([540.0, 420.0, 700.0, 500.0]);
    canvas.circle([620.0, 500.0], 60.0, 6.0, RED);
    canvas.pop_clip();
    canvas.stroke_rect([540.0, 420.0, 700.0, 500.0], 1.0, 0.0, DIM);
    y += 100.0;
    // Text at its sizes.
    for (k, size) in [10.0f32, 12.0, 14.0, 18.0, 24.0, 32.0, 48.0]
        .into_iter()
        .enumerate()
    {
        let colour = if k % 2 == 0 { GREEN } else { AMBER };
        canvas.text(
            [30.0, y],
            size,
            &format!("{size} PX  M LASER  LRM 15  SHD-2D  0123456789"),
            colour,
            Align::Left,
        );
        y += size * 1.25 + 4.0;
    }
    // Panels turned in 3D: the same card tilted back, yawed, and both.
    y += 20.0;
    for (k, (tilt, yaw)) in [(0.0f32, 0.0f32), (50.0, 0.0), (0.0, 40.0), (40.0, -30.0)]
        .into_iter()
        .enumerate()
    {
        let x = 30.0 + k as f32 * 180.0;
        let anchor = [x + 75.0, y + 150.0];
        canvas.enter(Panel::posed(
            canvas.size,
            anchor,
            tilt.to_radians(),
            yaw.to_radians(),
            0.0,
            HUD_FIELD,
        ));
        canvas.fill_rect([x, y, x + 150.0, y + 150.0], 6.0, [8, 30, 16, 200]);
        canvas.stroke_rect([x, y, x + 150.0, y + 150.0], 1.5, 6.0, GREEN);
        canvas.circle([x + 75.0, y + 60.0], 40.0, 2.0, GREEN);
        canvas.line([x + 75.0, y + 60.0], [x + 105.0, y + 35.0], 2.0, AMBER);
        canvas.text(
            [x + 75.0, y + 130.0],
            20.0,
            &format!("{tilt} / {yaw}"),
            GREEN,
            Align::Centre,
        );
        canvas.flat();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_rim_retains_per_glyph_quarter_positions() {
        for (y, width) in [(0.5, 1.5), (-19.7, 1.25), (40.4, 2.25), (61.0, 3.0)] {
            let offsets = rim_offsets(y, width);
            for x in [-6.875, -0.125, 0.0, 1.125, 3.625, 55.3, 1919.97] {
                let (whole, _) = quartered(x);
                let expected = std::array::from_fn(|k| {
                    let a = k as f32 * std::f32::consts::TAU / RIM_COPIES as f32;
                    let (copy, quarter) = quartered(x + width * a.sin());
                    (
                        (copy - whole) as i8,
                        quarter,
                        ((y - width * a.cos()).round() - y.round()) as i8,
                    )
                });
                assert_eq!(rim_copies(x, whole, &offsets), expected);
            }
        }
    }

    #[test]
    fn shared_layout_preserves_glyphs_kerning_and_exact_pen_positions() {
        let mut atlas = GlyphAtlas::new();
        let canvas = Canvas::new((960, 600), &mut atlas);
        let mut all = String::new();
        for &(first, second, _) in crate::kerning_table::PAIRS {
            all.extend([first, second]);
        }
        all.extend((0..=127u8).map(char::from));
        for text in ["", "AV LT 12/40", "Café • Пример 日本語", &all] {
            for size in [11.0, 13.5, 16.25, 57.37] {
                let line = canvas.lay(size, text);
                let font = canvas.atlas.font.as_scaled(PxScale::from(size));
                let mut previous = None;
                let mut pen = 0.0_f32;
                assert_eq!(line.glyphs.len(), text.chars().count());
                for (c, &(id, kern, advance)) in text.chars().zip(&line.glyphs) {
                    let expected = font.glyph_id(c);
                    let adjustment = previous.map(|p| kerning(&font, p, c));
                    assert_eq!(id, expected);
                    assert_eq!(kern.map(f32::to_bits), adjustment.map(f32::to_bits));
                    assert_eq!(advance.to_bits(), font.h_advance(expected).to_bits());
                    if let Some(k) = adjustment {
                        pen += k;
                    }
                    pen += font.h_advance(expected);
                    previous = Some(c);
                }
                assert_eq!(line.width.to_bits(), pen.to_bits());
                assert_eq!(canvas.atlas.width(size, text).to_bits(), pen.to_bits());
            }
        }
    }

    fn draw(size: (u32, u32), record: impl FnOnce(&mut Canvas<'_>)) -> Vec<[u8; 4]> {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new(size, &mut atlas);
        record(&mut canvas);
        let instances = std::mem::take(&mut canvas.instances);
        let panels = std::mem::take(&mut canvas.panels);
        let mut target = vec![[0u8; 4]; (size.0 * size.1) as usize];
        rasterise(&instances, &atlas.texels, &panels, &mut target, size.0);
        target
    }

    /// **A flat line's rim from the atlas looks as its sixteen copies did**
    /// (item 17): the same lines at several sizes, pens and rim widths,
    /// drawn both ways over a bright field and compared by the RGB.
    #[test]
    fn a_rim_from_the_atlas_matches_the_sixteen_copies() {
        const FIELD: [u8; 4] = [205, 225, 170, 255];
        const TEXT: Colour = [120, 255, 140, 255];
        let size = (320, 90);
        let over_field = |record: &dyn Fn(&mut Canvas<'_>)| {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new(size, &mut atlas);
            record(&mut canvas);
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut target = vec![FIELD; (size.0 * size.1) as usize];
            rasterise(&instances, &atlas.texels, &panels, &mut target, size.0);
            target
        };
        let (mut worst, mut off, mut pixels, mut rimmed) = (0u8, 0usize, 0usize, 0usize);
        // The HUD's faint rim; and a cockpit screen's legend, large and
        // rimmed opaque at a twentieth of its size (off a half pixel: the
        // copies).
        for (words, px, at, width, rim) in [
            ("HEADING 274", 13.5, [20.25, 30.6], 1.5, [0, 0, 0, 26]),
            ("AMMO 12/40", 11.0, [8.5, 25.0], 1.5, [0, 0, 0, 26]),
            ("Tgt: Catapult", 16.25, [30.75, 40.4], 2.25, [0, 0, 0, 26]),
            ("RANGE 1,240 M", 22.0, [12.0, 45.9], 3.0, [0, 0, 0, 26]),
            ("FUEL", 57.37, [60.3, 70.6], 2.87, [0, 0, 0, 255]),
        ] {
            let rim: Colour = rim;
            let old = over_field(&|c| {
                for k in 0..RIM_COPIES {
                    let a = k as f32 * std::f32::consts::TAU / RIM_COPIES as f32;
                    let place = [at[0] + width * a.sin(), at[1] - width * a.cos()];
                    c.text(place, px, words, rim, Align::Left);
                }
                c.text(at, px, words, TEXT, Align::Left);
            });
            let new = over_field(&|c| {
                c.text_rimmed(at, px, words, TEXT, rim, width, Align::Left);
            });
            for (o, n) in old.iter().zip(&new) {
                let d = (0..3).map(|k| o[k].abs_diff(n[k])).max().unwrap_or(0);
                worst = worst.max(d);
                off += usize::from(d > 6);
                rimmed += usize::from(o[..3] != FIELD[..3]);
            }
            pixels += old.len();
        }
        println!(
            "rim from the atlas against the sixteen copies: worst {worst} levels; {off} of {rimmed} drawn pixels more than 6 levels apart ({pixels} in all)"
        );
        assert!(rimmed > 1_000, "the lines were drawn: {rimmed}");
        // Sixteen blends rounded against one: a few levels, no more.
        assert!(worst <= 10, "worst {worst}");
        assert!(off * 200 <= rimmed, "{off} of {rimmed}");
    }

    /// **On a plane a rim is its sixteen copies, instance for instance**
    /// (item 17: the line laid out once for all of them), on one of the
    /// Enhanced HUD's own planes, sheared and foreshortened.
    #[test]
    fn a_rim_on_a_plane_is_its_sixteen_copies_exactly() {
        let forward: Matrix3 = [
            0.4712, -1.0103, 1070.9, 0.0, -0.43, 955.2, 0.0, -0.001_052, 1.587,
        ];
        let panel = Panel {
            forward,
            inverse: invert(&forward).expect("an invertible plane"),
        };
        let rim: Colour = [0, 0, 0, 26];
        let text: Colour = [120, 255, 140, 255];
        for (words, px, at, width) in [
            ("HEADING 274", 13.5, [20.25, 30.6], 1.5),
            ("Tgt: Catapult", 16.25, [-40.75, 12.4], 2.25),
        ] {
            let mut instances = Vec::new();
            for old in [true, false] {
                let mut atlas = GlyphAtlas::new();
                let mut canvas = Canvas::new((1920, 1080), &mut atlas);
                canvas.enter(panel);
                if old {
                    for k in 0..RIM_COPIES {
                        let a = k as f32 * std::f32::consts::TAU / RIM_COPIES as f32;
                        let place = [at[0] + width * a.sin(), at[1] - width * a.cos()];
                        canvas.text(place, px, words, rim, Align::Centre);
                    }
                    canvas.text(at, px, words, text, Align::Centre);
                } else {
                    canvas.text_rimmed(at, px, words, text, rim, width, Align::Centre);
                }
                instances.push(std::mem::take(&mut canvas.instances));
            }
            assert!(instances[0].len() > 100, "{}", instances[0].len());
            assert_eq!(instances[0], instances[1], "{words}");
        }
    }

    /// The covered area, in pixels.
    fn area(target: &[[u8; 4]]) -> f32 {
        target.iter().map(|p| f32::from(p[3]) / 255.0).sum()
    }

    /// **Each shape covers its own area**, to within its edge's pixels.
    #[test]
    fn a_shape_covers_its_area() {
        let white = [255, 255, 255, 255];
        let rect = draw((64, 64), |c| {
            c.fill_rect([10.0, 10.0, 50.0, 30.0], 0.0, white)
        });
        assert!((area(&rect) - 800.0).abs() < 1.0, "{}", area(&rect));
        let disc = draw((64, 64), |c| c.disc([32.0, 32.0], 20.0, white));
        let expected = std::f32::consts::PI * 400.0;
        assert!(
            (area(&disc) - expected).abs() < expected * 0.01,
            "{}",
            area(&disc)
        );
        let line = draw((64, 64), |c| c.line([10.0, 20.0], [50.0, 20.0], 2.0, white));
        // 40 long and 2 wide, and its round ends' disc.
        let expected = 80.0 + std::f32::consts::PI;
        assert!((area(&line) - expected).abs() < 3.0, "{}", area(&line));
        let triangle = draw((64, 64), |c| {
            c.triangle([10.0, 10.0], [50.0, 10.0], [10.0, 50.0], white)
        });
        assert!((area(&triangle) - 800.0).abs() < 8.0, "{}", area(&triangle));
        let ring = draw((128, 128), |c| c.circle([64.0, 64.0], 40.0, 4.0, white));
        let expected = std::f32::consts::TAU * 40.0 * 4.0;
        assert!(
            (area(&ring) - expected).abs() < expected * 0.02,
            "{}",
            area(&ring)
        );
        let half = draw((128, 128), |c| {
            c.arc([64.0, 64.0], 40.0, 4.0, 0.0, std::f32::consts::PI, white)
        });
        assert!(
            (area(&half) - expected / 2.0).abs() < expected * 0.03,
            "{}",
            area(&half)
        );
    }

    /// Shapes of every kind the cut reaches, at sizes and angles the radar
    /// draws and past them: rings and arcs thin and wide, stroked
    /// rectangles square and rounded, long lines every way, one on a
    /// panel entered flat, and a disc and text the cut leaves whole.
    fn cut_shapes(c: &mut Canvas<'_>) {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f32 / (1u64 << 53) as f32
        };
        c.fill_rect([0.0, 0.0, 512.0, 384.0], 0.0, [0, 0, 0, 255]);
        c.fill_rect([0.0, 0.0, 512.0, 384.0], 0.0, [8, 30, 12, 200]);
        for k in 0..24 {
            let centre = [40.0 + 430.0 * next(), 30.0 + 320.0 * next()];
            let radius = 4.0 + 380.0 * next();
            let width = [0.4, 1.0, 1.5, 2.0, 6.0, 17.0][k % 6];
            let colour = [61, 226, 92, (40.0 + 200.0 * next()) as u8];
            if k % 3 == 0 {
                let start = std::f32::consts::TAU * next();
                c.arc(centre, radius, width, start, 5.0 * next(), colour);
            } else {
                c.circle(centre, radius, width, colour);
            }
        }
        for k in 0..12 {
            let x0 = 500.0 * next() - 20.0;
            let y0 = 370.0 * next() - 20.0;
            let r = [
                x0,
                y0,
                x0 + 20.0 + 300.0 * next(),
                y0 + 20.0 + 250.0 * next(),
            ];
            let radius = [0.0, 2.0, 9.0][k % 3];
            c.stroke_rect(r, [0.5, 1.5, 3.0, 12.0][k % 4], radius, [200, 200, 90, 160]);
        }
        for k in 0..24 {
            let a = [512.0 * next(), 384.0 * next()];
            let b = [512.0 * next() - 40.0, 384.0 * next() + 30.0];
            c.line(a, b, [0.6, 1.5, 3.0, 7.0][k % 4], [120, 255, 160, 220]);
        }
        c.enter(Panel::FLAT);
        c.circle([256.0, 192.0], 176.0, 1.5, [61, 226, 92, 255]);
        c.line([20.0, 380.0], [500.0, 4.0], 1.5, [61, 226, 92, 255]);
        c.flat();
        c.disc([256.0, 192.0], 60.0, [10, 40, 200, 90]);
        c.text(
            [200.0, 200.0],
            24.0,
            "200 M",
            [61, 226, 92, 255],
            Align::Left,
        );
    }

    /// **A shape's cut quad draws the same pixels** (K8, `Canvas::trim`):
    /// the shapes drawn whole and cut, rasterised, are the same to the
    /// byte, over a ground they blend onto; and the cut covers well under
    /// what the whole quads did.
    #[test]
    fn cut_quads_draw_the_same_pixels() {
        let size = (512, 384);
        let whole = draw(size, cut_shapes);
        let cut = draw(size, |c| {
            c.trim = true;
            cut_shapes(c);
        });
        let differ = whole.iter().zip(&cut).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{differ} pixels differ");
        assert!(whole.iter().any(|p| p[1] > 40), "the shapes drew");
        let quads = |trim: bool| {
            let mut atlas = GlyphAtlas::new();
            let mut c = Canvas::new(size, &mut atlas);
            c.trim = trim;
            cut_shapes(&mut c);
            c.instances
                .iter()
                .map(|i| ((i.quad[2] - i.quad[0]) * (i.quad[3] - i.quad[1])) as u64)
                .sum::<u64>()
        };
        let (before, after) = (quads(false), quads(true));
        assert!(after * 2 < before, "{after} of {before}");
    }

    /// **Every pixel a shape covers lies in one of its cut quads, and in
    /// one only**: each instance drawn whole against its cut instances,
    /// pixel by pixel, by the coverage both backends share.
    #[test]
    fn a_cut_keeps_every_pixel_its_shape_covers() {
        let size = (512, 384);
        let mut glyphs = GlyphAtlas::new();
        let mut whole = Canvas::new(size, &mut glyphs);
        cut_shapes(&mut whole);
        let (whole, panels) = (whole.instances, whole.panels);
        let mut atlas = GlyphAtlas::new();
        let mut cut = Canvas::new(size, &mut atlas);
        cut.trim = true;
        cut_shapes(&mut cut);
        let cut = cut.instances;
        let mut at = 0;
        for i in &whole {
            // Its cut instances follow in order, the same shape each.
            let mut pieces = Vec::new();
            while at < cut.len()
                && cut[at].p == i.p
                && cut[at].kind == i.kind
                && cut[at].colour == i.colour
                && cut[at].panel == i.panel
            {
                pieces.push(cut[at].quad);
                at += 1;
            }
            assert!(!pieces.is_empty(), "{i:?} left no piece");
            for q in &pieces {
                assert!(
                    q[0] >= i.quad[0]
                        && q[1] >= i.quad[1]
                        && q[2] <= i.quad[2]
                        && q[3] <= i.quad[3]
                );
            }
            for y in i.quad[1] as u32..i.quad[3] as u32 {
                for x in i.quad[0] as u32..i.quad[2] as u32 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let held = pieces
                        .iter()
                        .filter(|q| px > q[0] && px < q[2] && py > q[1] && py < q[3])
                        .count();
                    assert!(held <= 1, "{x},{y} in {held} pieces of {i:?}");
                    if coverage(i, [px, py], &glyphs.texels, &panels) > 0.0 {
                        assert_eq!(held, 1, "{x},{y} covered by {i:?} but in no piece");
                    }
                }
            }
        }
        assert_eq!(at, cut.len(), "every cut instance paired");
    }

    /// **The still ground is held only over an opaque fill of the whole
    /// canvas**, and let go by an edit reaching back into it.
    #[test]
    fn the_still_ground_needs_an_opaque_page() {
        let mut atlas = GlyphAtlas::new();
        let mut c = Canvas::new((512, 384), &mut atlas);
        c.fill_rect([0.0, 0.0, 512.0, 384.0], 0.0, [0, 0, 0, 255]);
        c.fill_rect([0.0, 0.0, 512.0, 384.0], 0.0, [8, 30, 12, 200]);
        c.hold_still();
        assert_eq!(c.still, Some(2));
        c.line([0.0, 0.0], [40.0, 40.0], 2.0, [255; 4]);
        c.fade_since(2, 0.5);
        assert_eq!(c.still, Some(2), "an edit after it");
        c.fade_since(1, 0.5);
        assert_eq!(c.still, None, "an edit into it");
        let mut atlas = GlyphAtlas::new();
        let mut c = Canvas::new((512, 384), &mut atlas);
        c.fill_rect([0.0, 0.0, 512.0, 384.0], 0.0, [0, 0, 0, 200]);
        c.hold_still();
        assert_eq!(c.still, None, "a ground that lets the screen through");
    }

    /// **An arc runs clockwise from twelve o'clock**: a quarter from 0 lies
    /// up and to the right of its centre.
    #[test]
    fn an_arc_runs_clockwise_from_twelve() {
        let t = draw((100, 100), |c| {
            c.arc(
                [50.0, 50.0],
                30.0,
                4.0,
                0.0,
                std::f32::consts::FRAC_PI_2,
                [255; 4],
            )
        });
        let at = |x: u32, y: u32| t[(y * 100 + x) as usize][3];
        assert!(at(71, 29) > 200, "up and right");
        assert_eq!(at(29, 29), 0, "not up and left");
        assert_eq!(at(71, 71), 0, "not down and right");
    }

    /// **The clip holds**: nothing is drawn outside it.
    #[test]
    fn the_clip_holds() {
        let t = draw((64, 64), |c| {
            c.push_clip([16.0, 16.0, 48.0, 48.0]);
            c.fill_rect([0.0, 0.0, 64.0, 64.0], 0.0, [255; 4]);
            c.pop_clip();
        });
        assert!((area(&t) - 1024.0).abs() < 0.5, "{}", area(&t));
    }

    /// **Text draws**, at its width, from the cache, and a second line of
    /// the same glyphs changes nothing in it.
    #[test]
    fn text_draws_from_the_cache() {
        let mut atlas = GlyphAtlas::new();
        let width;
        {
            let mut canvas = Canvas::new((200, 40), &mut atlas);
            width = canvas.text([10.0, 30.0], 20.0, "HEAT 42", [255; 4], Align::Left);
            assert_eq!(
                canvas.instances.len(),
                6,
                "a glyph a letter, none for the space"
            );
        }
        let revision = atlas.revision;
        let mut canvas = Canvas::new((200, 40), &mut atlas);
        canvas.text([10.0, 30.0], 20.0, "HEAT 42", [255; 4], Align::Left);
        assert_eq!(canvas.atlas.revision, revision);
        assert!(width > 40.0 && width < 90.0, "{width}");
    }

    /// **An untilted panel is the frame itself**: its homography the
    /// identity, and what is drawn on it the same pixels as flat.
    #[test]
    fn an_untilted_panel_is_the_frame() {
        let size = (200, 120);
        let panel = Panel::posed(size, [80.0, 60.0], 0.0, 0.0, 0.0, HUD_FIELD);
        for (a, b) in panel.forward.iter().zip(Panel::FLAT.forward) {
            assert!((a - b).abs() < 1e-5, "{:?}", panel.forward);
        }
        let scene = |c: &mut Canvas<'_>| {
            c.circle([80.0, 60.0], 30.0, 3.0, [255; 4]);
            c.text([40.0, 100.0], 16.0, "HEAT 42", [255; 4], Align::Left);
        };
        let flat = draw(size, scene);
        let posed = draw(size, |c| {
            c.enter(panel);
            scene(c);
        });
        let differ = flat.iter().zip(&posed).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0);
    }

    /// **A plane tilted back narrows toward its top and leans in toward
    /// the centre**: a square right of the frame's centre, its foot on the
    /// anchor, projects with its top edge shorter than its foot and moved
    /// toward the centre; the anchor stays where it was.
    #[test]
    fn a_plane_tilted_back_narrows_and_leans_in() {
        let size = (1920, 1080);
        let (x0, x1, y0, y1) = (1100.0f32, 1160.0f32, 700.0f32, 900.0f32);
        let panel = Panel::posed(size, [1130.0, y1], 40f32.to_radians(), 0.0, 0.0, HUD_FIELD);
        let at = |p: [f32; 2]| apply(&panel.forward, p);
        let anchor = at([1130.0, y1]);
        assert!((anchor[0] - 1130.0).abs() < 1e-2 && (anchor[1] - y1).abs() < 1e-2);
        let (tl, tr, bl, br) = (at([x0, y0]), at([x1, y0]), at([x0, y1]), at([x1, y1]));
        assert!(tr[0] - tl[0] < br[0] - bl[0], "the top is narrower");
        assert!(
            (tl[0] + tr[0]) / 2.0 < (bl[0] + br[0]) / 2.0,
            "the top leans in"
        );
        assert!(tl[1] > y0, "the top comes down, foreshortened");
        // And back: the inverse takes the frame's point onto the plane.
        let back = apply(&panel.inverse, tl);
        assert!((back[0] - x0).abs() < 1e-2 && (back[1] - y0).abs() < 1e-2);
    }

    /// **The device draws what the CPU draws**: the review sheet on both
    /// backends, over the same opaque frame, to within a few levels a
    /// channel (their arithmetic is the same, their rounding and `sin` may
    /// not be), and no more than a hair of pixels further apart. With
    /// `MERCS_INSTRUMENT_OUT` set, both pictures and their difference are
    /// written there, the review's sheet.
    #[test]
    #[ignore = "needs a GPU adapter"]
    fn the_device_draws_what_the_cpu_draws() {
        use mercs_render::device::Device;
        const KEY: [u8; 4] = [9, 18, 27, 255];
        let (width, height) = (760, 1100);
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((width, height), &mut atlas);
        sheet(&mut canvas);
        let instances = std::mem::take(&mut canvas.instances);
        let panels = std::mem::take(&mut canvas.panels);
        let mut cpu = vec![KEY; (width * height) as usize];
        rasterise(&instances, &atlas.texels, &panels, &mut cpu, width);
        let mut device = crate::hardware::Hardware::headless(width, height).expect("a GPU adapter");
        assert_eq!(device.begin_frame(KEY), Ok(true));
        device.frame_boundary();
        let drawn = device
            .record_instruments(
                &pack(&instances),
                &pack_panels(&panels),
                &atlas.texels,
                atlas.revision,
            )
            .expect("the device draws the instruments");
        assert_eq!(drawn, instances.len());
        let gpu = device.read_back().expect("a read-back").colour;
        let worst = cpu
            .iter()
            .zip(&gpu)
            .map(|(a, b)| (0..4).map(|k| a[k].abs_diff(b[k])).max().unwrap())
            .collect::<Vec<u8>>();
        let far = worst.iter().filter(|&&d| d > 2).count();
        let most = worst.iter().copied().max().unwrap_or(0);
        if let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") {
            let out = std::path::PathBuf::from(out);
            std::fs::create_dir_all(&out).expect("the output directory");
            let diff: Vec<[u8; 4]> = worst
                .iter()
                .map(|&d| {
                    let v = (u16::from(d) * 40).min(255) as u8;
                    [v, v, v, 255]
                })
                .collect();
            for (name, pixels) in [("cpu", &cpu), ("gpu", &gpu), ("diff", &diff)] {
                let png = mercs_render::png::encode_rgba(width, height, pixels);
                std::fs::write(out.join(format!("sheet-{name}.png")), png).expect("a PNG");
            }
        }
        println!(
            "instruments: {} instances on {} panels; the backends differ by at most {most} levels, {far} pixels by more than 2",
            instances.len(),
            panels.len()
        );
        assert!(
            far * 1000 < worst.len(),
            "{far} pixels differ by more than 2 levels"
        );
    }

    /// **The packing is the shader's**: an instance a stride, a panel three
    /// rows of four, and the device's and the shader's constants these.
    #[test]
    fn the_packing_is_the_shaders() {
        let bytes = pack(&[Instance {
            quad: [1.0, 2.0, 3.0, 4.0],
            p: [0.0; 8],
            kind: GLYPH,
            colour: [1, 2, 3, 4],
            panel: 7,
        }]);
        assert_eq!(bytes.len(), STRIDE);
        assert_eq!(&bytes[48..52], &GLYPH.to_le_bytes());
        assert_eq!(&bytes[52..56], &[1, 2, 3, 4]);
        assert_eq!(&bytes[56..60], &7u32.to_le_bytes());
        assert_eq!(pack_panels(&[Panel::FLAT]).len(), 48);
        assert_eq!(STRIDE, crate::hardware::instrument::STRIDE);
        assert_eq!(ATLAS_SIDE, crate::hardware::instrument::ATLAS_SIDE);
        assert_eq!(MAX_PANELS, crate::hardware::instrument::MAX_PANELS);
        let shader = include_str!("hardware/instrument.wgsl");
        for (name, value) in [
            ("SEGMENT", SEGMENT),
            ("ARC", ARC),
            ("DISC", DISC),
            ("RECT", RECT),
            ("CONVEX", CONVEX),
            ("GLYPH", GLYPH),
            ("MAP", MAP),
            ("SECTOR", SECTOR),
            ("ATLAS_SIDE", ATLAS_SIDE),
            ("MAX_PANELS", MAX_PANELS as u32),
        ] {
            assert!(
                shader.contains(&format!("const {name}: u32 = {value}u;")),
                "{name}"
            );
        }
        assert!(shader.contains("panels: array<vec4<f32>, 192>,"));
    }

    /// **A line of words on a turned plane keeps one baseline**: a row of
    /// `I`s on a plane rolled 4 degrees and widened 1.3 times, each bar's
    /// ink centred on the one straight line within a fifth of a pixel. Each
    /// bitmap stands on whole pixels; placing each glyph there whole, as
    /// the first cut did, stepped them up to half a pixel off the line (the
    /// owner, 2026-09-29).
    #[test]
    fn a_line_on_a_turned_plane_keeps_its_baseline() {
        let (w, h) = (420u32, 120u32);
        let (sin, cos) = 4.0f32.to_radians().sin_cos();
        let k = 1.3;
        let panel = Panel::from_forward([k * cos, -sin, 30.0, k * sin, cos, 40.0, 0.0, 0.0, 1.0]);
        let frame = draw((w, h), |c| {
            c.enter(panel);
            c.text(
                [0.0, 30.0],
                30.0,
                "I I I I I I I I I I I I I I I I",
                [255; 4],
                Align::Left,
            );
        });
        // Each bar: the columns its ink spans, and its ink's middle.
        let ink = |x: u32, y: u32| f32::from(frame[(y * w + x) as usize][3]) / 255.0;
        let mut bars: Vec<(f32, f32)> = Vec::new();
        let mut run: Option<(f32, f32, f32)> = None;
        for x in 0..w {
            let column: f32 = (0..h).map(|y| ink(x, y)).sum();
            if column > 0.05 {
                let moment: f32 = (0..h).map(|y| ink(x, y) * (y as f32 + 0.5)).sum();
                let (m, sx, s) = run.unwrap_or((0.0, 0.0, 0.0));
                run = Some((m + moment, sx + column * (x as f32 + 0.5), s + column));
            } else if let Some((m, sx, s)) = run.take() {
                bars.push((sx / s, m / s));
            }
        }
        assert_eq!(bars.len(), 16, "the bars");
        // The line through them, by least squares, and each one's distance.
        let n = bars.len() as f32;
        let (mx, my) = bars
            .iter()
            .fold((0.0, 0.0), |(a, b), p| (a + p.0 / n, b + p.1 / n));
        let slope = bars.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f32>()
            / bars.iter().map(|p| (p.0 - mx).powi(2)).sum::<f32>();
        let worst = bars
            .iter()
            .map(|p| (p.1 - (my + slope * (p.0 - mx))).abs())
            .fold(0.0f32, f32::max);
        assert!((slope - sin / cos).abs() < 0.01, "slope {slope}");
        assert!(worst < 0.2, "a bar {worst} pixels off the line");
    }

    /// **Words are kerned by the face's own pairs** (its GPOS table,
    /// `kerning_table`): `LT` and `AV` set closer than their bare advances,
    /// `CATAPULT`'s `LT` among them, where every pair had been set apart.
    #[test]
    fn words_are_kerned_by_the_faces_pairs() {
        let atlas = GlyphAtlas::new();
        for pair in ["LT", "AV", "AT", "TA"] {
            let (a, b) = pair.split_at(1);
            let apart = atlas.width(100.0, a) + atlas.width(100.0, b);
            let kerned = atlas.width(100.0, pair);
            assert!(kerned < apart - 3.0, "{pair}: {kerned} against {apart}");
        }
        assert_eq!(atlas.width(100.0, "HH"), 2.0 * atlas.width(100.0, "H"));
    }

    /// **Two drawings blend by their alpha** (E9's mode switch): the
    /// second's alphas taken the share of the way from the first's, the
    /// first dropped; a drawing that does not pair up stands as drawn.
    #[test]
    fn two_drawings_blend_by_their_alpha() {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((100, 100), &mut atlas);
        let old = canvas.mark();
        canvas.fill_rect([0.0, 0.0, 10.0, 10.0], 0.0, [61, 226, 92, 255]);
        let new = canvas.mark();
        canvas.fill_rect([0.0, 0.0, 10.0, 10.0], 0.0, [61, 226, 92, 102]);
        canvas.blend_alpha(old, new, 0.5);
        assert_eq!(canvas.instances.len(), 1);
        assert_eq!(canvas.instances[0].colour, [61, 226, 92, 179]);
        let old = canvas.mark();
        canvas.fill_rect([0.0, 0.0, 10.0, 10.0], 0.0, [0, 0, 0, 255]);
        let new = canvas.mark();
        canvas.fill_rect([0.0, 0.0, 10.0, 10.0], 0.0, [0, 0, 0, 40]);
        canvas.fill_rect([0.0, 0.0, 10.0, 10.0], 0.0, [0, 0, 0, 40]);
        canvas.blend_alpha(old, new, 0.5);
        assert_eq!(canvas.instances.len(), 3);
        assert_eq!(canvas.instances[1].colour[3], 40, "unpaired: as drawn");
    }

    /// **A drawing moves whole** (E9's tearing): its rectangle and the
    /// plane it is drawn on shift together, so a pixel of it lands `dx`
    /// along; what was drawn before it stays.
    #[test]
    fn a_drawing_shifts_whole() {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((100, 100), &mut atlas);
        canvas.fill_rect([0.0, 0.0, 5.0, 5.0], 0.0, [255; 4]);
        let mark = canvas.mark();
        canvas.fill_rect([10.0, 10.0, 20.0, 20.0], 0.0, [255; 4]);
        let before = canvas.instances[1];
        canvas.shift_since(mark, 7.0);
        let after = canvas.instances[1];
        assert_eq!(after.quad[0], before.quad[0] + 7.0);
        assert_eq!(after.quad[2], before.quad[2] + 7.0);
        assert_eq!(canvas.instances[0].panel, 0, "the earlier drawing stays");
        let plane = canvas.panels[after.panel as usize];
        let back = apply(&plane.inverse, [17.0, 12.0]);
        assert!((back[0] - 10.0).abs() < 1e-4 && (back[1] - 12.0).abs() < 1e-4);
    }
}
