//! The software device: the rasteriser's back half, behind the seam.
//!
//! Everything here is what a *device* does in the original's division of
//! labour: the rectangle clip on divided coordinates with the texel pair
//! premultiplied by the reciprocal W, the fan from vertex 0, the
//! perspective-correct interpolation, the wrapped nearest fetch, the
//! modulation by the light term, the fog blend by `255 − byte`, the
//! source-over blend, and the less-or-equal compare with the offset in
//! device steps. It is one of the two implementations of
//! [`Device`](crate::device::Device); the other is the `wgpu` device in
//! `mercs-client`, and the nine laws that exist in both are pinned by
//! `docs/PLAN_GPU_PORT.md`, section 1.5.
//!
//! **Its fill choices are its own.** A rasteriser that pays per fragment
//! fills an axis-aligned sprite square by texel runs, draws the glows into a
//! layer at a quarter of the frame's resolution and composites once, and
//! fills a coarse pane at a step and blits it up. Each is keyed on the
//! submission's own shape and policy and none crosses the seam, so a
//! hardware device draws the same submissions plainly. The pictures are the
//! same, pixel for pixel where a test says so and to within the layer's
//! level or two where it does not.
//!
//! **Two things it does not do.** It shades from the first vertex's
//! intensity and colour rather than interpolating them, because the
//! submission stage submits one light term per face; Gouraud alpha exists
//! only on the glow path, and Gouraud *light* only where a submission asks
//! for it with [`VertexShading::Gouraud`], which is the shell's authored
//! Mech bay and nothing a mission draws. And a translucent face's fan may blend a pixel on
//! its shared diagonal twice, because the span walk's edge tolerance is
//! what keeps cracks out of opaque fans and the top-left rule wants
//! fixed-point edges in that loop; the glow and shadow paths have them, the
//! textured path does not yet. Recorded in the client handover.

use crate::device::{
    ClipRect, DepthPolicy, Device, DeviceVertex, FogDepth, Mode, Submission, VertexShading,
    Viewport, fan,
};
use crate::palette::{DisplayPalette, PaletteRemap, Transition};
use crate::raster::{DEVICE_DEPTH_STEP, DrawStats, Framebuffer, GLOW_LAYER_DOWNSCALE};
use crate::texture::Texture;

/// The attributes a vertex carries through the clip, as floats so the lerp
/// is one loop: x, y, depth, reciprocal W, u/w, v/w, fog fraction, three
/// intensities, four colour channels.
type Attrs = [f32; 14];
const AX: usize = 0;
const AY: usize = 1;
const ADEPTH: usize = 2;
const ARW: usize = 3;
const AUW: usize = 4;
const AVW: usize = 5;
const AFOG: usize = 6;
const AI: usize = 7;
const AC: usize = 10;

/// A polygon can gain one corner per clip edge.
const MAX_CLIPPED: usize = 12 + 4;

/// A coarse pane: a scratch framebuffer at a step, blitted back when the
/// viewport ends. The large radar's `MERCS_RADAR_STEP`, inside the device.
struct Scratch {
    frame: Framebuffer,
    step: u32,
}

/// The software rasteriser as a device over a framebuffer.
pub struct SoftwareDevice<'a> {
    frame: &'a mut Framebuffer,
    images: &'a [Texture],
    viewport: Viewport,
    clip: ClipRect,
    fog_colour: [u8; 3],
    /// The fog's depth law for the pass in force, evaluated at every
    /// fragment. See [`Device::set_fog_depth`].
    fog_depth: Option<FogDepth>,
    scratch: Option<Scratch>,
    glow: Option<GlowLayer>,
    /// The glow layer's downscale; [`GLOW_LAYER_DOWNSCALE`] by default and
    /// `1` for a comparison that wants the exact picture.
    pub glow_downscale: u32,
}

impl<'a> SoftwareDevice<'a> {
    /// A device over `frame`, sampling `images` by handle index, with the
    /// whole frame as its first viewport.
    pub fn new(frame: &'a mut Framebuffer, images: &'a [Texture]) -> Self {
        let viewport = Viewport::frame(frame.width, frame.height);
        let clip = ClipRect::from_rect(crate::overlay::Rect::new(
            0,
            0,
            viewport.rect.width,
            viewport.rect.height,
        ));
        Self {
            frame,
            images,
            viewport,
            clip,
            fog_colour: [0, 0, 0],
            fog_depth: None,
            scratch: None,
            glow: None,
            glow_downscale: GLOW_LAYER_DOWNSCALE,
        }
    }

    /// Composite the glow layer and blit a coarse pane back: what ends a
    /// viewport.
    fn flush(&mut self) {
        if let Some(layer) = self.glow.take() {
            match &mut self.scratch {
                Some(scratch) => layer.composite(&mut scratch.frame),
                None => layer.composite(self.frame),
            }
        }
        if let Some(scratch) = self.scratch.take() {
            let rect = self.viewport.rect;
            self.frame.blit_scaled(
                &scratch.frame,
                rect.x,
                rect.y,
                scratch.step,
                rect.width.max(0) as u32,
                rect.height.max(0) as u32,
            );
        }
    }

    /// The target a triangle is drawn into, with the scale and offset from
    /// viewport pixels into it.
    fn target(&mut self) -> (&mut Framebuffer, f32, f32, f32) {
        let (w, _) = self.viewport.size();
        match &mut self.scratch {
            Some(scratch) => {
                let scale = scratch.frame.width as f32 / w as f32;
                (&mut scratch.frame, scale, 0.0, 0.0)
            }
            None => (
                self.frame,
                1.0,
                self.viewport.rect.x as f32,
                self.viewport.rect.y as f32,
            ),
        }
    }

    fn map_depth(&self, depth: f32) -> f32 {
        let (min, max) = self.viewport.depth_range;
        min + depth * (max - min)
    }

    fn attrs_of(&self, v: &DeviceVertex) -> Attrs {
        let mut a = [0.0f32; 14];
        a[AX] = v.x;
        a[AY] = v.y;
        a[ADEPTH] = self.map_depth(v.depth);
        a[ARW] = v.reciprocal_w;
        a[AUW] = v.u * v.reciprocal_w;
        a[AVW] = v.v * v.reciprocal_w;
        a[AFOG] = f32::from(255 - v.fog) / 255.0;
        a[AI] = f32::from(v.intensity[0]);
        a[AI + 1] = f32::from(v.intensity[1]);
        a[AI + 2] = f32::from(v.intensity[2]);
        for i in 0..4 {
            a[AC + i] = f32::from(v.colour[i]);
        }
        a
    }

    /// Sutherland–Hodgman against the clip rectangle, in viewport pixels,
    /// every attribute lerped linearly, which is exact for quantities affine
    /// in screen space: depth, the reciprocal W and the premultiplied texel
    /// pair among them. Returns the kept count; fewer than three is nothing.
    fn clip_rect(&self, input: &[Attrs], out: &mut [Attrs; MAX_CLIPPED]) -> usize {
        let edges: [(usize, f32, bool); 4] = [
            (AX, self.clip.x_min(), true),
            (AX, self.clip.x_max(), false),
            (AY, self.clip.y_min(), true),
            (AY, self.clip.y_max(), false),
        ];
        let mut polygon = [[0.0f32; 14]; MAX_CLIPPED];
        let mut count = input.len().min(MAX_CLIPPED);
        polygon[..count].copy_from_slice(&input[..count]);
        for (axis, bound, keep_above) in edges {
            let distance = |a: &Attrs| {
                if keep_above {
                    a[axis] - bound
                } else {
                    bound - a[axis]
                }
            };
            let mut kept = [[0.0f32; 14]; MAX_CLIPPED];
            let mut keeping = 0;
            for index in 0..count {
                let current = polygon[index];
                let next = polygon[(index + 1) % count];
                let d0 = distance(&current);
                let d1 = distance(&next);
                if d0 >= 0.0 {
                    kept[keeping] = current;
                    keeping += 1;
                }
                if (d0 >= 0.0) != (d1 >= 0.0) && keeping < MAX_CLIPPED {
                    let t = d0 / (d0 - d1);
                    let mut lerped = [0.0f32; 14];
                    for i in 0..14 {
                        lerped[i] = current[i] + (next[i] - current[i]) * t;
                    }
                    kept[keeping] = lerped;
                    keeping += 1;
                }
            }
            polygon = kept;
            count = keeping;
            if count < 3 {
                *out = polygon;
                return 0;
            }
        }
        *out = polygon;
        count
    }

    /// Whether four vertices are an axis-aligned rectangle in the order the
    /// sprite builder lays them: corners 0 and 1 share a column, 0 and 3 a
    /// row.
    fn is_axis_aligned_quad(vertices: &[DeviceVertex]) -> bool {
        vertices.len() == 4
            && (vertices[0].x - vertices[1].x).abs() <= 1e-3
            && (vertices[0].y - vertices[3].y).abs() <= 1e-3
            && (vertices[2].x - vertices[3].x).abs() <= 1e-3
            && (vertices[2].y - vertices[1].y).abs() <= 1e-3
    }

    /// Whether the four texel pairs are the sprite builder's own table.
    fn has_sprite_texels(vertices: &[DeviceVertex]) -> bool {
        let table = crate::raster::sprite_texels();
        vertices.len() == 4
            && vertices
                .iter()
                .zip(table.iter())
                .all(|(v, t)| (v.u - t[0]).abs() <= 1e-6 && (v.v - t[1]).abs() <= 1e-6)
    }
}

impl Device for SoftwareDevice<'_> {
    fn begin_viewport(&mut self, viewport: Viewport) {
        self.flush();
        self.viewport = viewport;
        let (w, h) = viewport.size();
        self.clip = ClipRect::from_rect(crate::overlay::Rect::new(0, 0, w as i32, h as i32));
        if viewport.clear_depth {
            let rect = viewport.rect;
            for y in rect.y.max(0)..(rect.y + rect.height.max(0)).min(self.frame.height as i32) {
                for x in rect.x.max(0)..(rect.x + rect.width.max(0)).min(self.frame.width as i32) {
                    self.frame.depth[y as usize * self.frame.width as usize + x as usize] =
                        f32::INFINITY;
                }
            }
        }
        if viewport.coarse_step > 1 {
            let step = viewport.coarse_step;
            let rect = viewport.rect;
            let frame = self.frame.copy_rect_stepped(rect.x, rect.y, w, h, step);
            self.scratch = Some(Scratch { frame, step });
        }
    }

    fn set_fog_colour(&mut self, colour: [u8; 3]) {
        self.fog_colour = colour;
    }

    fn set_fog_depth(&mut self, law: Option<FogDepth>) {
        self.fog_depth = law;
    }

    fn set_clip(&mut self, clip: ClipRect) {
        let (w, h) = self.viewport.size();
        self.clip = ClipRect {
            values: [
                clip.x_min().max(0.0),
                clip.y_max().min(h as f32),
                clip.x_max().min(w as f32),
                clip.y_min().max(0.0),
            ],
        };
    }

    fn submit(&mut self, submission: Submission<'_>, stats: &mut DrawStats) {
        let vertices = submission.vertices;
        if vertices.len() < 3 {
            return;
        }
        let policy = submission.depth;
        let mode = submission.mode;
        let image = match (mode.is_textured(), submission.texture) {
            (true, Some(handle)) => self
                .images
                .get(handle.0 as usize)
                .filter(|image| image.is_consistent()),
            _ => None,
        };
        if mode.is_textured() && image.is_none() {
            // A textured submission whose image did not resolve: the
            // submission stage sends a flat face instead, so this is a
            // caller's error rather than a picture. Draw nothing.
            return;
        }
        let fog_colour = self.fog_colour;
        let fog_depth = self.fog_depth;

        // **The fill choices, keyed on the submission's own shape.** Each is
        // decided before the rectangle clip, which would cut a huge square
        // into a polygon the fill could not recognise; the fills clip
        // themselves by rows.
        // A Gouraud submission takes none of the fast paths below: each of
        // them fills from one vertex's light by construction, which is the
        // one thing such a submission is asking not to happen. Nothing issues
        // one that would match them anyway — the bay submits world faces, not
        // sprite squares — so this is a guard rather than a branch that runs.
        let gouraud = submission.shading == VertexShading::Gouraud;
        if let Some(image) = image
            && !gouraud
            && !policy.test
            && Self::is_axis_aligned_quad(vertices)
            && Self::has_sprite_texels(vertices)
            && vertices
                .iter()
                .all(|v| (v.reciprocal_w - vertices[0].reciprocal_w).abs() <= 1e-9)
        {
            let corners: [[f32; 2]; 4] = std::array::from_fn(|i| [vertices[i].x, vertices[i].y]);
            let depth = self.map_depth(vertices[0].depth);
            let fog =
                (255 - vertices[0].fog != 0).then(|| f32::from(255 - vertices[0].fog) / 255.0);
            let intensity = vertices[0].intensity;
            let (target, scale, ox, oy) = self.target();
            let corners = corners.map(|c| [c[0] * scale + ox, c[1] * scale + oy]);
            let shading = Shading::Textured {
                image,
                intensity_fx: intensity.map(u32::from),
                keyed: mode == Mode::TexturedBlended,
                gouraud: false,
            };
            if let Some((wrote, _)) = fill_sprite_square(
                target,
                corners,
                &shading,
                fog.map(|f| (fog_colour, f)),
                depth,
                policy.write,
                stats,
            ) {
                if wrote {
                    stats.rasterised += 1;
                }
                return;
            }
        }
        if mode == Mode::FlatBlended
            && (policy == DepthPolicy::OVERLAY || policy == DepthPolicy::GLOW)
        {
            // The glow layer. **The policy is what names it**, and the two
            // it answers to are the glow's own; the shadow is the same mode
            // with one step rather than two and takes the fill below.
            let (target_w, target_h) = match &self.scratch {
                Some(s) => (s.frame.width, s.frame.height),
                None => (self.frame.width, self.frame.height),
            };
            let downscale = self.glow_downscale.max(1);
            // The viewport's depth range, taken before the layer's borrow.
            let (depth_min, depth_max) = self.viewport.depth_range;
            let layer = self
                .glow
                .get_or_insert_with(|| GlowLayer::new(target_w, target_h, downscale));
            let (scale, ox, oy) = match &self.scratch {
                Some(s) => (
                    s.frame.width as f32 / self.viewport.size().0 as f32,
                    0.0,
                    0.0,
                ),
                None => (
                    1.0,
                    self.viewport.rect.x as f32,
                    self.viewport.rect.y as f32,
                ),
            };
            let sx = layer.width as f32 / target_w as f32;
            let sy = layer.height as f32 / target_h as f32;
            let colour = [
                vertices[0].colour[0],
                vertices[0].colour[1],
                vertices[0].colour[2],
            ];
            // **The depth the composite will test with, carried per texel.**
            // The offset is flat, as it is for every blended submission, and
            // it is folded in here so the composite has nothing to add. A
            // policy that does not test carries [`GLOW_IN_FRONT`], which is
            // what puts the original's glow in front of everything without
            // the composite needing to know which policy it was.
            let offset = policy.offset_steps * DEVICE_DEPTH_STEP;
            let mut wrote = false;
            for [a, b, c] in fan(vertices.len()) {
                let screen: [[f32; 4]; 3] = [a, b, c].map(|i| {
                    let v = &vertices[i];
                    [
                        (v.x * scale + ox) * sx,
                        (v.y * scale + oy) * sy,
                        f32::from(v.colour[3]) / 255.0,
                        if policy.test {
                            depth_min + v.depth * (depth_max - depth_min) + offset
                        } else {
                            GLOW_IN_FRONT
                        },
                    ]
                });
                wrote |= rasterise_glow(layer, screen, colour);
            }
            if wrote {
                stats.rasterised += 1;
            }
            return;
        }
        if mode == Mode::FlatBlended
            && !policy.test
            && policy.write
            && Self::is_axis_aligned_quad(vertices)
        {
            // A particle's square: pixel centres inside the half-open box.
            let depth = self.map_depth(vertices[0].depth);
            let colour = vertices[0].colour;
            let (target, scale, ox, oy) = self.target();
            let x0 = vertices[0].x.min(vertices[3].x) * scale + ox;
            let x1 = vertices[0].x.max(vertices[3].x) * scale + ox;
            let y0 = vertices[0].y.min(vertices[1].y) * scale + oy;
            let y1 = vertices[0].y.max(vertices[1].y) * scale + oy;
            if fill_open_rect(target, [x0, y0, x1, y1], colour, depth, stats) {
                stats.rasterised += 1;
            }
            return;
        }

        // The general case: clip, fan, fill. **The clip is skipped when
        // every corner already lies inside the rectangle**, which is every
        // submission the stage makes, since it clips in clip space before
        // the divide; the clip stays for a caller that does not, and costs
        // four compares a corner when it is not needed.
        let count = vertices.len().min(MAX_CLIPPED);
        let mut clipped = [[0.0f32; 14]; MAX_CLIPPED];
        for (out, v) in clipped.iter_mut().zip(vertices) {
            *out = self.attrs_of(v);
        }
        let inside = vertices[..count].iter().all(|v| {
            v.x >= self.clip.x_min()
                && v.x <= self.clip.x_max()
                && v.y >= self.clip.y_min()
                && v.y <= self.clip.y_max()
        });
        let kept = if inside {
            count
        } else {
            let attrs = clipped;
            self.clip_rect(&attrs[..count], &mut clipped)
        };
        if kept < 3 {
            return;
        }
        let first = &vertices[0];
        let flat_colour = first.colour;
        let intensity_fx = first.intensity.map(u32::from);
        let (target, scale, ox, oy) = self.target();
        for a in clipped.iter_mut().take(kept) {
            a[AX] = a[AX] * scale + ox;
            a[AY] = a[AY] * scale + oy;
        }
        let mut wrote = false;
        let mut degenerate = true;
        for [a, b, c] in fan(kept) {
            let tri = [clipped[a], clipped[b], clipped[c]];
            let (drew, had_area) = if mode == Mode::FlatBlended {
                // The shadow's path: fixed-point edges under the top-left
                // rule, a flat alpha, tested and offset as the policy says,
                // never written back.
                rasterise_blended_fixed(target, tri, flat_colour, policy, stats)
            } else {
                let shading = match image {
                    Some(image) => Shading::Textured {
                        image,
                        intensity_fx,
                        keyed: mode == Mode::TexturedBlended,
                        gouraud,
                    },
                    // **An untextured face is shaded flat even here.** Its
                    // colour arrived already multiplied by one light, which
                    // is what the submission stage does for a flat face, so
                    // there is nothing per corner left to interpolate. The
                    // bay textures every surface it authors and counts what
                    // does not bind, so reaching this is a surface that
                    // failed to resolve — which should look wrong.
                    None => Shading::Flat(flat_colour),
                };
                rasterise_span(target, tri, &shading, policy, fog_colour, fog_depth, stats)
            };
            wrote |= drew;
            degenerate &= !had_area;
        }
        if degenerate {
            stats.degenerate += 1;
        } else if wrote {
            stats.rasterised += 1;
        }
    }

    fn frame_boundary(&mut self) {
        self.flush();
    }

    fn remap(&mut self, remap: &PaletteRemap, display: &DisplayPalette) {
        self.flush();
        remap.apply(self.frame, display);
    }

    fn transition(&mut self, transition: &Transition) {
        self.flush();
        transition.apply(self.frame);
    }

    fn vignette(&mut self, vignette: &crate::palette::Vignette) {
        self.flush();
        vignette.apply(self.frame);
    }

    /// The frame itself: the HUD draws straight into it, as it always has,
    /// so the period option's picture is the one that was flown.
    fn hud_surface(&mut self) -> Option<&mut Framebuffer> {
        self.flush();
        Some(self.frame)
    }

    /// Premultiplied source-over, texel for texel, where the layer covers
    /// anything.
    fn overlay(&mut self, layer: &Framebuffer) {
        self.flush();
        let width = self.frame.width.min(layer.width) as usize;
        let height = self.frame.height.min(layer.height) as usize;
        for y in 0..height {
            let from = y * layer.width as usize;
            let to = y * self.frame.width as usize;
            for x in 0..width {
                let texel = layer.colour[from + x];
                let coverage = u32::from(texel[3]);
                if coverage == 0 {
                    continue;
                }
                let under = &mut self.frame.colour[to + x];
                if coverage == 255 {
                    *under = [texel[0], texel[1], texel[2], 255];
                    continue;
                }
                let keep = 255 - coverage;
                let mix = |source: u8, below: u8| {
                    (u32::from(source) + u32::from(below) * keep / 255) as u8
                };
                *under = [
                    mix(texel[0], under[0]),
                    mix(texel[1], under[1]),
                    mix(texel[2], under[2]),
                    255,
                ];
            }
        }
    }

    /// **The period option keeps nothing.** Its frame is in memory and the
    /// screen is blended into it texel for texel, exactly as the HUD's layer
    /// is, so the revision buys this device nothing: there is no upload to
    /// skip, and the blend has to run whatever the screen last did. At 1440p
    /// that is four milliseconds on a frame this device spends sixty-four
    /// on, and the period option is not the 1440p target.
    fn screen(&mut self, layer: &Framebuffer, _revision: u64) {
        self.overlay(layer);
    }
}

/// What a fragment takes its colour from.
enum Shading<'a> {
    /// One colour for the whole primitive, with its alpha.
    Flat([u8; 4]),
    /// An image sampled per fragment, modulated by the light term in 8.8.
    ///
    /// **Whether it keys is the submission's, not the image's.** This device
    /// used to read `Texture::carries_alpha` at the fragment, which is the
    /// same answer the submission stage reaches for every face but one: a
    /// windscreen shares the sky's cloud sheet and must not key against the
    /// hull behind it, so the stage sends it as
    /// [`Mode::TexturedOpaque`](crate::device::Mode::TexturedOpaque) over an
    /// image that carries alpha. Reading the image here overrode that and
    /// the canopy stayed a hole. The hardware device has always taken the
    /// mode, because a pipeline is chosen by it.
    Textured {
        image: &'a Texture,
        /// The light the whole primitive is modulated by, in 8.8 — read off
        /// the first vertex, and the only light when `gouraud` is clear.
        intensity_fx: [u32; 3],
        /// Whether a texel with alpha below full keys against the frame.
        keyed: bool,
        /// **Whether the light is interpolated across the primitive** rather
        /// than taken from `intensity_fx`, which is
        /// [`VertexShading::Gouraud`] reaching the fill. The three channels
        /// ride in the clipped attributes at [`AI`] and are lerped by the
        /// rectangle clip like any other, so a corner the clip generates
        /// carries its own light.
        ///
        /// Set only by the shell's authored Mech bay; see
        /// [`crate::raster::SmoothFace`].
        gouraud: bool,
    },
}

/// Source-over for one channel with the coverage as a byte: `(s × a + d ×
/// (255 − a)) / 255`, rounded rather than truncated, so a surface blended
/// against itself at full alpha comes back unchanged.
fn blend_byte(source: u8, destination: u8, alpha: u32) -> u8 {
    ((u32::from(source) * alpha + u32::from(destination) * (255 - alpha) + 127) / 255) as u8
}

/// A colour blended towards the fog colour by a fraction, in 8.8 fixed
/// point: the fraction becomes `0..=256` once and each channel is one
/// multiply and shift, rounded. `Fog::blend` in the rasteriser's own words.
fn fog_blend(colour: [u8; 4], fog: [u8; 3], fraction: f32) -> [u8; 4] {
    if fraction <= 0.0 {
        return colour;
    }
    let weight = (fraction.min(1.0) * 256.0 + 0.5) as i32;
    let mix = |c: u8, f: u8| -> u8 {
        (i32::from(c) + (((i32::from(f) - i32::from(c)) * weight + 128) >> 8)) as u8
    };
    [
        mix(colour[0], fog[0]),
        mix(colour[1], fog[1]),
        mix(colour[2], fog[2]),
        colour[3],
    ]
}

/// The general fill: one screen-space triangle, stepped along each row
/// across its span, perspective-correct through the interpolated reciprocal
/// W, depth-tested less-or-equal with the policy's slope-scaled offset.
/// Returns whether it wrote a pixel and whether it had any area.
fn rasterise_span(
    target: &mut Framebuffer,
    tri: [Attrs; 3],
    shading: &Shading<'_>,
    policy: DepthPolicy,
    fog_colour: [u8; 3],
    fog_depth: Option<FogDepth>,
    stats: &mut DrawStats,
) -> (bool, bool) {
    let width = target.width as f32;
    let height = target.height as f32;
    // screen: x, y, depth, rw, uw, vw, and the three light channels — the
    // last three read only under `gouraud`, and each an affine quantity in
    // screen space like the depth beside it rather than a perspective-correct
    // one. That is the ordinary Gouraud approximation and it is what a device
    // of the period would have done with a light it interpolated at all.
    const SI: usize = 6;
    let screen: [[f32; 9]; 3] = tri.map(|a| {
        [
            a[AX],
            a[AY],
            a[ADEPTH],
            a[ARW],
            a[AUW],
            a[AVW],
            a[AI],
            a[AI + 1],
            a[AI + 2],
        ]
    });
    let fog_corners = {
        let f = [tri[0][AFOG], tri[1][AFOG], tri[2][AFOG]];
        f.iter().any(|v| *v > 0.0).then_some(f)
    };

    let area = (screen[1][0] - screen[0][0]) * (screen[2][1] - screen[0][1])
        - (screen[2][0] - screen[0][0]) * (screen[1][1] - screen[0][1]);
    if area.abs() < 1e-6 {
        return (false, false);
    }

    let min_x = screen
        .iter()
        .fold(f32::MAX, |a, v| a.min(v[0]))
        .floor()
        .max(0.0) as u32;
    let max_x = (screen.iter().fold(f32::MIN, |a, v| a.max(v[0])).ceil()).min(width - 1.0);
    let min_y = screen
        .iter()
        .fold(f32::MAX, |a, v| a.min(v[1]))
        .floor()
        .max(0.0) as u32;
    let max_y = (screen.iter().fold(f32::MIN, |a, v| a.max(v[1])).ceil()).min(height - 1.0);
    if max_x < 0.0 || max_y < 0.0 {
        return (false, true);
    }
    let max_x = max_x as u32;
    let max_y = max_y as u32;
    // **A box wholly off the frame's right or bottom edge is inverted**: its
    // minimum was never clamped and its maximum was, so `min > max`.
    if min_x > max_x || min_y > max_y {
        return (false, true);
    }

    let inverse_area = 1.0 / area;

    // **Slope-scaled**: the larger of depth's two screen gradients is one
    // pixel's worth of depth change. See `Face::depth_offset_steps`.
    let depth_offset = if policy.offset_steps == 0.0 {
        0.0
    } else {
        let (dz1, dz2) = (screen[1][2] - screen[0][2], screen[2][2] - screen[0][2]);
        let along_x = (dz1 * (screen[2][1] - screen[0][1]) - dz2 * (screen[1][1] - screen[0][1]))
            * inverse_area;
        let along_y = (dz2 * (screen[1][0] - screen[0][0]) - dz1 * (screen[2][0] - screen[0][0]))
            * inverse_area;
        let gradient = along_x.abs().max(along_y.abs());
        policy.offset_steps * (DEVICE_DEPTH_STEP + gradient)
    };

    // **The fragment loop, stepped rather than re-evaluated.** See the
    // rasteriser's history in `raster.rs`; the arithmetic is unchanged.
    const EDGE_TOLERANCE: f32 = -1e-5;
    let (x0, y0) = (screen[0][0], screen[0][1]);
    let dw0_dx = -(screen[1][1] - y0) * inverse_area;
    let dw1_dx = (screen[2][1] - y0) * inverse_area;
    let plane = |term: usize| -> (f32, f32, f32) {
        let t0 = screen[0][term];
        (t0, screen[1][term] - t0, screen[2][term] - t0)
    };
    let (z0, dz1, dz2) = plane(2);
    let (r0, dr1, dr2) = plane(3);
    let (u0, du1, du2) = plane(4);
    let (v0, dv1, dv2) = plane(5);
    let light_planes = [plane(SI), plane(SI + 1), plane(SI + 2)];
    let fog_plane = fog_corners.map(|f| (f[0], f[1] - f[0], f[2] - f[0]));

    let mask_of = |extent: u16| -> i32 {
        if extent.is_power_of_two() {
            i32::from(extent) - 1
        } else {
            0
        }
    };
    let textured = match shading {
        Shading::Textured {
            image,
            intensity_fx,
            keyed,
            gouraud,
        } => Some((
            *image,
            f32::from(image.width),
            f32::from(image.height),
            i32::from(image.width),
            i32::from(image.height),
            *keyed,
            *intensity_fx,
            (mask_of(image.width), mask_of(image.height)),
            // **The unmodulated short cut cannot be taken under Gouraud**: it
            // is the claim that the light leaves every texel alone, and a
            // light that varies across the primitive has not been looked at
            // yet when this is decided.
            !*gouraud && intensity_fx.iter().all(|channel| *channel >= 256),
            *gouraud,
        )),
        Shading::Flat(_) => None,
    };
    let flat = match shading {
        Shading::Flat(colour) => *colour,
        Shading::Textured { .. } => [0, 0, 0, 255],
    };
    let flat_alpha = u32::from(flat[3]);

    let stride = target.width as usize;
    let Framebuffer {
        depth: depths,
        colour: colours,
        ..
    } = target;
    let mut wrote = false;
    let mut tested = 0u64;
    let mut written = 0u64;
    let px0 = min_x as f32 + 0.5;
    let span_of = |f0: f32, d: f32, lo: &mut f32, hi: &mut f32| {
        if d > 0.0 {
            *lo = lo.max((EDGE_TOLERANCE - f0) / d);
        } else if d < 0.0 {
            *hi = hi.min((EDGE_TOLERANCE - f0) / d);
        } else if f0 < EDGE_TOLERANCE {
            *lo = f32::MAX;
        }
    };
    let dw2_dx = -(dw0_dx + dw1_dx);
    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        let row_w0 =
            ((screen[1][0] - x0) * (py - y0) - (px0 - x0) * (screen[1][1] - y0)) * inverse_area;
        let row_w1 =
            ((px0 - x0) * (screen[2][1] - y0) - (screen[2][0] - x0) * (py - y0)) * inverse_area;
        let row_w2 = 1.0 - row_w0 - row_w1;
        let (mut lo, mut hi) = (0.0f32, (max_x - min_x) as f32);
        span_of(row_w0, dw0_dx, &mut lo, &mut hi);
        span_of(row_w1, dw1_dx, &mut lo, &mut hi);
        span_of(row_w2, dw2_dx, &mut lo, &mut hi);
        if lo > hi {
            continue;
        }
        let first = lo.max(0.0).ceil() as u32;
        let last = hi.min((max_x - min_x) as f32).floor() as u32;
        if first > last {
            continue;
        }
        let offset = first as f32;
        let mut w0 = row_w0 + dw0_dx * offset;
        let mut w1 = row_w1 + dw1_dx * offset;
        let row = y as usize * stride;
        let start = row + min_x as usize + first as usize;
        let end = row + min_x as usize + last as usize;
        let depth_row = &mut depths[start..=end];
        let colour_row = &mut colours[start..=end];
        for (stored_depth, stored_colour) in depth_row.iter_mut().zip(colour_row.iter_mut()) {
            let (a0, a1) = (w0, w1);
            w0 += dw0_dx;
            w1 += dw1_dx;
            let a2 = 1.0 - a0 - a1;
            if a0 < EDGE_TOLERANCE || a1 < EDGE_TOLERANCE || a2 < EDGE_TOLERANCE {
                continue;
            }
            let depth = z0 + a1 * dz1 + a0 * dz2 + depth_offset;
            tested += 1;
            // **Less *or equal*, which is the original's own compare.**
            if policy.test && depth > *stored_depth {
                continue;
            }
            // **The fog at this fragment, from its own depth.** The device
            // evaluates the law rather than interpolating the vertices' bytes;
            // see `Device::set_fog_depth` for why a clamped byte cannot
            // describe the curve across the floor. The per-vertex plane is
            // what a caller that set no law still gets.
            let reciprocal_w = r0 + a1 * dr1 + a0 * dr2;
            let fog_fraction = match fog_depth {
                Some(law) => {
                    let fraction = law.fraction(1.0 / reciprocal_w);
                    (fraction > 0.0).then_some(fraction)
                }
                None => fog_plane.map(|(f0, df1, df2)| f0 + a1 * df1 + a0 * df2),
            };
            // The texel's alpha, which decides whether a floored policy
            // writes this fragment's depth (ADR 0150); whole where untextured.
            let mut coverage = u8::MAX;
            let colour = match textured {
                Some((
                    image,
                    width_f,
                    height_f,
                    width,
                    height,
                    keyed,
                    intensity_fx,
                    (width_mask, height_mask),
                    unmodulated,
                    gouraud,
                )) => {
                    let inverse = 1.0 / reciprocal_w;
                    let u = (u0 + a1 * du1 + a0 * du2) * inverse;
                    let v = (v0 + a1 * dv1 + a0 * dv2) * inverse;
                    let wrap = |coordinate: f32, extent_f: f32, extent: i32, mask: i32| -> usize {
                        let scaled = (coordinate * extent_f).floor();
                        if !scaled.is_finite() {
                            return 0;
                        }
                        let at = scaled as i32;
                        if mask == 0 {
                            at.rem_euclid(extent) as usize
                        } else {
                            (at & mask) as usize
                        }
                    };
                    let texel = image.texels[wrap(v, height_f, height, height_mask)
                        * width as usize
                        + wrap(u, width_f, width, width_mask)];
                    // **A fully clear texel is not drawn at all**, and writes
                    // no depth.
                    if keyed && texel[3] == 0 {
                        continue;
                    }
                    if keyed {
                        coverage = texel[3];
                    }
                    // **This fragment's own light under Gouraud**, the
                    // primitive's otherwise. The modulation is the same
                    // integer shift either way — the interpolated 8.8 value
                    // is rounded to the same word the flat path holds — so a
                    // primitive whose three corners carry one light draws
                    // exactly what it drew before this branch existed.
                    let light = if gouraud {
                        // Clamped at the intensity that leaves a texel
                        // alone: the light was clamped to full before it was
                        // put in the corner, so both endpoints of the lerp
                        // hold at most that and the clamp is a floor and a
                        // ceiling on arithmetic rather than a policy.
                        let full = f32::from(crate::device::DeviceVertex::FULL);
                        let at = |(l0, dl1, dl2): (f32, f32, f32)| -> u32 {
                            (l0 + a1 * dl1 + a0 * dl2).round().clamp(0.0, full) as u32
                        };
                        [
                            at(light_planes[0]),
                            at(light_planes[1]),
                            at(light_planes[2]),
                        ]
                    } else {
                        intensity_fx
                    };
                    let lit = if unmodulated {
                        texel
                    } else {
                        [
                            ((u32::from(texel[0]) * light[0]) >> 8) as u8,
                            ((u32::from(texel[1]) * light[1]) >> 8) as u8,
                            ((u32::from(texel[2]) * light[2]) >> 8) as u8,
                            texel[3],
                        ]
                    };
                    // **The fog before the blend.**
                    let lit = match fog_fraction {
                        Some(fraction) => fog_blend(lit, fog_colour, fraction),
                        None => lit,
                    };
                    if keyed && texel[3] != 255 {
                        let alpha = u32::from(texel[3]);
                        let behind = *stored_colour;
                        [
                            blend_byte(lit[0], behind[0], alpha),
                            blend_byte(lit[1], behind[1], alpha),
                            blend_byte(lit[2], behind[2], alpha),
                            255,
                        ]
                    } else {
                        // **The frame is opaque, whatever the image's alpha
                        // byte says.** This used to carry the texel's own
                        // fourth byte through, and a record that carries no
                        // alpha simply leaves that channel zero — so every
                        // Mech drawn from a mode-zero image punched a
                        // transparent hole in the written frame. Nothing on
                        // screen showed it, because a blit takes the colour
                        // and the tail's overlay blends by the *layer's*
                        // alpha; every picture the instruments write did,
                        // and one of them cost this session an hour.
                        [lit[0], lit[1], lit[2], 255]
                    }
                }
                None => {
                    let lit = match fog_fraction {
                        Some(fraction) => fog_blend(flat, fog_colour, fraction),
                        None => flat,
                    };
                    if flat_alpha != 255 {
                        let behind = *stored_colour;
                        [
                            blend_byte(lit[0], behind[0], flat_alpha),
                            blend_byte(lit[1], behind[1], flat_alpha),
                            blend_byte(lit[2], behind[2], flat_alpha),
                            255,
                        ]
                    } else {
                        [lit[0], lit[1], lit[2], 255]
                    }
                }
            };
            if policy.write && coverage >= policy.write_floor {
                *stored_depth = depth;
            }
            *stored_colour = colour;
            written += 1;
            wrote = true;
        }
    }
    stats.pixels_tested += tested;
    stats.pixels_written += written;
    (wrote, true)
}

/// Fill an axis-aligned sprite square **by texel runs**: each pixel row maps
/// to one texel row, and along it the pixels that sample the same texel are
/// one run, coloured once and written together, or skipped together when
/// the texel is clear. Returns `None` for a square that is not axis-aligned.
///
/// A host choice for fill rate; the picture is the triangle path's pixel
/// for pixel, and the test in `raster.rs` holds the two equal. The square
/// is written at `depth` with no depth test.
fn fill_sprite_square(
    target: &mut Framebuffer,
    corners: [[f32; 2]; 4],
    shading: &Shading<'_>,
    fog: Option<([u8; 3], f32)>,
    depth: f32,
    write_depth: bool,
    stats: &mut DrawStats,
) -> Option<(bool, bool)> {
    if (corners[0][1] - corners[3][1]).abs() > 1e-3 || (corners[0][0] - corners[1][0]).abs() > 1e-3
    {
        return None;
    }
    let (x0, x1) = (corners[0][0], corners[3][0]);
    let (y0, y1) = (corners[0][1], corners[1][1]);
    let (span_x, span_y) = (x1 - x0, y1 - y0);
    if span_x.abs() < 1e-6 || span_y.abs() < 1e-6 {
        return Some((false, false));
    }
    let width = target.width as i64;
    let height = target.height as i64;
    // A pixel is covered when its centre lies within the square, closed at
    // both ends as the edge tolerance of the triangle path has it.
    let rows = |a: f32, b: f32, extent: i64| -> Option<(i64, i64)> {
        let (lo, hi) = (a.min(b), a.max(b));
        let first = ((lo - 0.5).ceil() as i64).max(0);
        let last = ((hi - 0.5).floor() as i64).min(extent - 1);
        (first <= last).then_some((first, last))
    };
    let Some((first_y, last_y)) = rows(y0, y1, height) else {
        return Some((false, true));
    };
    let Some((first_x, last_x)) = rows(x0, x1, width) else {
        return Some((false, true));
    };
    let mut wrote = false;
    match shading {
        Shading::Flat(colour) => {
            let colour = match fog {
                Some((fog_colour, fraction)) => fog_blend(*colour, fog_colour, fraction),
                None => *colour,
            };
            for y in first_y..=last_y {
                let row = y as usize * target.width as usize;
                for x in first_x..=last_x {
                    let index = row + x as usize;
                    if write_depth {
                        target.depth[index] = depth;
                    }
                    target.colour[index] = colour;
                }
                stats.pixels_tested += (last_x - first_x + 1) as u64;
                stats.pixels_written += (last_x - first_x + 1) as u64;
            }
            wrote = true;
        }
        Shading::Textured {
            image,
            intensity_fx,
            keyed,
            // This fill is reached only by a sprite square, which the general
            // path refuses to hand over under Gouraud.
            gouraud: _,
        } => {
            let (w, h) = (i64::from(image.width), i64::from(image.height));
            let keyed = *keyed;
            let texels_per_pixel = w as f32 / span_x;
            for y in first_y..=last_y {
                let v = (y as f32 + 0.5 - y0) / span_y;
                let tv = ((v * h as f32).floor() as i64).rem_euclid(h) as usize;
                let row = y as usize * target.width as usize;
                let mut x = first_x;
                while x <= last_x {
                    let u_texels = (x as f32 + 0.5 - x0) * texels_per_pixel;
                    let tu_raw = u_texels.floor() as i64;
                    let tu = tu_raw.rem_euclid(w) as usize;
                    let boundary = if texels_per_pixel > 0.0 {
                        x0 + (tu_raw + 1) as f32 / texels_per_pixel - 0.5
                    } else {
                        x0 + tu_raw as f32 / texels_per_pixel - 0.5
                    };
                    let run_end = if texels_per_pixel > 0.0 {
                        (boundary.ceil() as i64 - 1).min(last_x)
                    } else {
                        (boundary.floor() as i64).min(last_x)
                    }
                    .max(x);
                    let n = (run_end - x + 1) as u64;
                    let texel = image.texels[tv * w as usize + tu];
                    if keyed && texel[3] == 0 {
                        x = run_end + 1;
                        continue;
                    }
                    stats.pixels_tested += n;
                    let lit = [
                        ((u32::from(texel[0]) * intensity_fx[0]) >> 8) as u8,
                        ((u32::from(texel[1]) * intensity_fx[1]) >> 8) as u8,
                        ((u32::from(texel[2]) * intensity_fx[2]) >> 8) as u8,
                        texel[3],
                    ];
                    let lit = match fog {
                        Some((fog_colour, fraction)) => fog_blend(lit, fog_colour, fraction),
                        None => lit,
                    };
                    if keyed && texel[3] != 255 {
                        let alpha = u32::from(texel[3]);
                        for index in row + x as usize..=row + run_end as usize {
                            let behind = target.colour[index];
                            target.colour[index] = [
                                blend_byte(lit[0], behind[0], alpha),
                                blend_byte(lit[1], behind[1], alpha),
                                blend_byte(lit[2], behind[2], alpha),
                                255,
                            ];
                            if write_depth {
                                target.depth[index] = depth;
                            }
                        }
                    } else {
                        if write_depth {
                            target.depth[row + x as usize..=row + run_end as usize].fill(depth);
                        }
                        target.colour[row + x as usize..=row + run_end as usize].fill(lit);
                    }
                    stats.pixels_written += n;
                    wrote = true;
                    x = run_end + 1;
                }
            }
        }
    }
    Some((wrote, true))
}

/// A particle's square: every pixel whose centre lies in the half-open box
/// `[x0, x1) × [y0, y1)`, blended source-over at the colour's alpha and
/// written at `depth`, as the particle draw walked it. Returns whether it
/// wrote a pixel.
fn fill_open_rect(
    target: &mut Framebuffer,
    [x0, y0, x1, y1]: [f32; 4],
    colour: [u8; 4],
    depth: f32,
    stats: &mut DrawStats,
) -> bool {
    let width = target.width as i64;
    let height = target.height as i64;
    let first_x = ((x0 - 0.5).ceil() as i64).max(0);
    let last_x = ((x1 - 0.5).ceil() as i64 - 1).min(width - 1);
    let first_y = ((y0 - 0.5).ceil() as i64).max(0);
    let last_y = ((y1 - 0.5).ceil() as i64 - 1).min(height - 1);
    if first_x > last_x || first_y > last_y {
        return false;
    }
    let alpha = u32::from(colour[3]);
    let mut wrote = false;
    for y in first_y..=last_y {
        let row = y as usize * target.width as usize;
        for x in first_x..=last_x {
            let index = row + x as usize;
            let behind = target.colour[index];
            target.colour[index] = [
                blend_byte(colour[0], behind[0], alpha),
                blend_byte(colour[1], behind[1], alpha),
                blend_byte(colour[2], behind[2], alpha),
                255,
            ];
            target.depth[index] = depth;
            wrote = true;
        }
        stats.pixels_tested += (last_x - first_x + 1) as u64;
        stats.pixels_written += (last_x - first_x + 1) as u64;
    }
    wrote
}

/// Whether a pixel exactly on this edge belongs to the triangle: the
/// top-left rule. Of the two triangles that share an edge, wound the same
/// way, the edge runs in opposite directions, so exactly one owns its
/// pixels and no pixel is blended twice.
fn owns_edge<const N: usize>(from: [f32; N], to: [f32; N]) -> bool {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    dy < 0.0 || (dy == 0.0 && dx > 0.0)
}

/// One screen-space triangle of a flat-alpha submission — a shadow — blended
/// source-over at its alpha with the fan's shared edges owned by one
/// triangle apiece, depth-tested with the policy's flat offset and never
/// written back. Returns whether it wrote a pixel and whether it had area.
///
/// **Fixed point, so the shared edge is exact.** Corners snap to sixteenths
/// and the three edge functions are integers walked by their slope, or the
/// top-left rule owns a pixel twice and a seam darkens every spoke.
fn rasterise_blended_fixed(
    target: &mut Framebuffer,
    tri: [Attrs; 3],
    colour: [u8; 4],
    policy: DepthPolicy,
    stats: &mut DrawStats,
) -> (bool, bool) {
    let width = target.width as f32;
    let height = target.height as f32;
    let mut screen: [[f32; 3]; 3] = tri.map(|a| [a[AX], a[AY], a[ADEPTH]]);
    let signed = (screen[1][0] - screen[0][0]) * (screen[2][1] - screen[0][1])
        - (screen[2][0] - screen[0][0]) * (screen[1][1] - screen[0][1]);
    if signed.abs() < 1e-6 {
        return (false, false);
    }
    if signed < 0.0 {
        screen.swap(1, 2);
    }
    let owns = [
        owns_edge(screen[1], screen[2]),
        owns_edge(screen[2], screen[0]),
        owns_edge(screen[0], screen[1]),
    ];
    let min_x = screen
        .iter()
        .fold(f32::MAX, |a, v| a.min(v[0]))
        .floor()
        .max(0.0);
    let max_x = screen
        .iter()
        .fold(f32::MIN, |a, v| a.max(v[0]))
        .ceil()
        .min(width - 1.0);
    let min_y = screen
        .iter()
        .fold(f32::MAX, |a, v| a.min(v[1]))
        .floor()
        .max(0.0);
    let max_y = screen
        .iter()
        .fold(f32::MIN, |a, v| a.max(v[1]))
        .ceil()
        .min(height - 1.0);
    if max_x < min_x || max_y < min_y {
        return (false, true);
    }
    const SUB: f32 = 16.0;
    let snap = |v: f32| (v * SUB).round() as i64;
    let sx: [[i64; 2]; 3] = std::array::from_fn(|i| [snap(screen[i][0]), snap(screen[i][1])]);
    let area = (sx[1][0] - sx[0][0]) * (sx[2][1] - sx[0][1])
        - (sx[2][0] - sx[0][0]) * (sx[1][1] - sx[0][1]);
    if area <= 0 {
        return (false, true);
    }
    let inverse_area = 1.0 / area as f32;
    // Flat, not slope-scaled: see `SHADOW_DEPTH_STEPS`.
    let offset = policy.offset_steps * DEVICE_DEPTH_STEP;
    let edge = |a: [i64; 2], b: [i64; 2], px: i64, py: i64| {
        (a[0] - px) * (b[1] - py) - (b[0] - px) * (a[1] - py)
    };
    let step = [
        (sx[1][1] - sx[2][1]) * SUB as i64,
        (sx[2][1] - sx[0][1]) * SUB as i64,
        (sx[0][1] - sx[1][1]) * SUB as i64,
    ];
    let first_x = (min_x as i64) * SUB as i64 + SUB as i64 / 2;
    // **The shadow's own arithmetic, kept to the byte**: `under × (1 − α)`
    // truncated, as `rasterise_shadow` wrote it, plus the source's share for
    // a colour that is not black. A rounded blend lands one level higher on
    // half the values and the shadow tests pin the truncation.
    let alpha_f = f32::from(colour[3]) / 255.0;
    let keep = 1.0 - alpha_f;
    let mut wrote = false;
    let mut tested = 0u64;
    let mut written = 0u64;
    for y in (min_y as u32)..=(max_y as u32) {
        let py = i64::from(y) * SUB as i64 + SUB as i64 / 2;
        let mut e = [
            edge(sx[1], sx[2], first_x, py),
            edge(sx[2], sx[0], first_x, py),
            edge(sx[0], sx[1], first_x, py),
        ];
        let row = (y as usize) * (target.width as usize);
        for x in (min_x as u32)..=(max_x as u32) {
            let (e0, e1, e2) = (e[0], e[1], e[2]);
            e[0] += step[0];
            e[1] += step[1];
            e[2] += step[2];
            let inside = |e: i64, owned: bool| e > 0 || (e == 0 && owned);
            if !(inside(e0, owns[0]) && inside(e1, owns[1]) && inside(e2, owns[2])) {
                continue;
            }
            let index = row + x as usize;
            let (w0, w1, w2) = (
                e0 as f32 * inverse_area,
                e1 as f32 * inverse_area,
                e2 as f32 * inverse_area,
            );
            let depth = w0 * screen[0][2] + w1 * screen[1][2] + w2 * screen[2][2] + offset;
            tested += 1;
            if policy.test && depth > target.depth[index] {
                continue;
            }
            let under = target.colour[index];
            let mix = |c: u8, u: u8| (f32::from(u) * keep + f32::from(c) * alpha_f) as u8;
            target.colour[index] = [
                mix(colour[0], under[0]),
                mix(colour[1], under[1]),
                mix(colour[2], under[2]),
                255,
            ];
            if policy.write {
                target.depth[index] = depth;
            }
            written += 1;
            wrote = true;
        }
    }
    stats.pixels_tested += tested;
    stats.pixels_written += written;
    (wrote, true)
}

/// The depth a glow carries under the original's untested policy: nearer
/// than any normalised depth a viewport can map to, so the composite's
/// compare always passes.
///
/// **Finite on purpose.** An infinity here would meet a zero barycentric
/// weight at a triangle's own edge and interpolate to `NaN`, which is not
/// ordered against anything and would drop the pixel it fell on.
const GLOW_IN_FRONT: f32 = -1.0;

/// A premultiplied-alpha layer the glows are drawn into before one
/// composite over the frame. Source-over is associative, so blending the
/// glows among themselves here and the layer over the frame once is the
/// same picture as blending each glow over the frame in turn.
struct GlowLayer {
    width: u32,
    height: u32,
    downscale: u32,
    /// Premultiplied colour and alpha, `0..=1`, row-major from the top.
    texels: Vec<[f32; 4]>,
    /// **The depth the composite tests each texel at**, the policy's offset
    /// already folded in, and infinity where nothing has been blended.
    ///
    /// The nearest of whatever has been blended into the texel, because
    /// glows lie on the ground and two that overlap lie on the same ground;
    /// taking the nearer is what keeps a glow whole where its own rim
    /// crosses another's.
    depth: Vec<f32>,
    /// The rows and columns touched, so the composite visits no more.
    touched: Option<(u32, u32, u32, u32)>,
}

impl GlowLayer {
    fn new(frame_width: u32, frame_height: u32, downscale: u32) -> Self {
        let width = frame_width.div_ceil(downscale).max(1);
        let height = frame_height.div_ceil(downscale).max(1);
        Self {
            width,
            height,
            downscale,
            texels: vec![[0.0; 4]; (width as usize) * (height as usize)],
            depth: vec![f32::INFINITY; (width as usize) * (height as usize)],
            touched: None,
        }
    }

    fn blend(&mut self, x: u32, y: u32, colour: [u8; 3], alpha: f32, depth: f32) {
        let index = (y as usize) * (self.width as usize) + (x as usize);
        let under = self.texels[index];
        let keep = 1.0 - alpha;
        self.texels[index] = [
            f32::from(colour[0]) / 255.0 * alpha + under[0] * keep,
            f32::from(colour[1]) / 255.0 * alpha + under[1] * keep,
            f32::from(colour[2]) / 255.0 * alpha + under[2] * keep,
            alpha + under[3] * keep,
        ];
        self.depth[index] = self.depth[index].min(depth);
        self.touched = Some(match self.touched {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }

    /// Composite the layer over the frame, over the touched region only,
    /// bilinearly at a downscale above one and texel for texel at one.
    ///
    /// **This is where a glow is depth-tested**, one full-resolution pixel
    /// at a time against the frame's own buffer, and not where it was
    /// rasterised. The layer is coarse and the frame's depth is not: a
    /// ridge's silhouette lives in the frame's buffer at full resolution
    /// while a glow's own depth changes slowly across a decal lying on the
    /// ground, so testing here gives the ridge a clean edge that testing
    /// into the layer would have left in blocks of
    /// [`GLOW_LAYER_DOWNSCALE`](crate::raster::GLOW_LAYER_DOWNSCALE) pixels.
    ///
    /// The glow's depth is the nearest of the four texels the colour is
    /// interpolated from, which is the same conservative direction the
    /// policy's own pull takes; where none of them was ever written the
    /// pixel is drawn untested, which cannot arise while the alpha there is
    /// above nothing.
    fn composite(&self, target: &mut Framebuffer) {
        let Some((x0, y0, x1, y1)) = self.touched else {
            return;
        };
        let scale = self.downscale;
        let scale_f = scale as f32;
        let px0 = x0.saturating_sub(1) * scale;
        let py0 = y0.saturating_sub(1) * scale;
        let px1 = ((x1 + 2) * scale).min(target.width);
        let py1 = ((y1 + 2) * scale).min(target.height);
        let width = self.width as usize;
        let mut row: Vec<[f32; 4]> = vec![[0.0; 4]; width];
        let mut depth_row: Vec<f32> = vec![f32::INFINITY; width];
        for y in py0..py1 {
            let fy = ((y as f32 + 0.5) / scale_f - 0.5).max(0.0);
            let ty0 = (fy as u32).min(self.height - 1);
            let ty1 = (ty0 + 1).min(self.height - 1);
            let t = (fy - ty0 as f32).clamp(0.0, 1.0);
            let (upper, lower) = (
                &self.texels[ty0 as usize * width..(ty0 as usize + 1) * width],
                &self.texels[ty1 as usize * width..(ty1 as usize + 1) * width],
            );
            let (upper_depth, lower_depth) = (
                &self.depth[ty0 as usize * width..(ty0 as usize + 1) * width],
                &self.depth[ty1 as usize * width..(ty1 as usize + 1) * width],
            );
            let mut any = false;
            for (out, (a, b)) in row.iter_mut().zip(upper.iter().zip(lower)) {
                *out = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
                any |= out[3] > 0.0;
            }
            if !any {
                continue;
            }
            for (out, (a, b)) in depth_row
                .iter_mut()
                .zip(upper_depth.iter().zip(lower_depth))
            {
                *out = a.min(*b);
            }
            for x in px0..px1 {
                let fx = ((x as f32 + 0.5) / scale_f - 0.5).max(0.0);
                let tx0 = (fx as usize).min(width - 1);
                let tx1 = (tx0 + 1).min(width - 1);
                let s = (fx - tx0 as f32).clamp(0.0, 1.0);
                let (a, b) = (row[tx0], row[tx1]);
                let alpha = a[3] + (b[3] - a[3]) * s;
                if alpha <= 0.0 {
                    continue;
                }
                let index = (y as usize) * (target.width as usize) + (x as usize);
                let depth = depth_row[tx0].min(depth_row[tx1]);
                if depth.is_finite() && depth > target.depth[index] {
                    continue;
                }
                let under = target.colour[index];
                let keep = 1.0 - alpha;
                let channel = |i: usize| {
                    let glow = a[i] + (b[i] - a[i]) * s;
                    (glow * 255.0 + f32::from(under[i]) * keep)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                target.colour[index] = [channel(0), channel(1), channel(2), 255];
            }
        }
    }
}

/// One layer-space triangle of a glow, its alpha in each corner's third
/// component and the depth the composite will test at in the fourth,
/// interpolated across the layer as a Gouraud device interpolates a vertex
/// alpha, blended source-over into the layer under the top-left rule on
/// fixed-point edges. Returns whether it wrote a texel.
fn rasterise_glow(target: &mut GlowLayer, mut screen: [[f32; 4]; 3], colour: [u8; 3]) -> bool {
    let width = target.width as f32;
    let height = target.height as f32;
    let area = (screen[1][0] - screen[0][0]) * (screen[2][1] - screen[0][1])
        - (screen[2][0] - screen[0][0]) * (screen[1][1] - screen[0][1]);
    if area.abs() < 1e-6 {
        return false;
    }
    if area < 0.0 {
        screen.swap(1, 2);
    }
    let owns = [
        owns_edge(screen[1], screen[2]),
        owns_edge(screen[2], screen[0]),
        owns_edge(screen[0], screen[1]),
    ];
    let min_x = screen
        .iter()
        .fold(f32::MAX, |a, v| a.min(v[0]))
        .floor()
        .max(0.0);
    let max_x = screen
        .iter()
        .fold(f32::MIN, |a, v| a.max(v[0]))
        .ceil()
        .min(width - 1.0);
    let min_y = screen
        .iter()
        .fold(f32::MAX, |a, v| a.min(v[1]))
        .floor()
        .max(0.0);
    let max_y = screen
        .iter()
        .fold(f32::MIN, |a, v| a.max(v[1]))
        .ceil()
        .min(height - 1.0);
    if max_x < min_x || max_y < min_y {
        return false;
    }
    let mut wrote = false;
    const SUB: f32 = 16.0;
    let snap = |v: f32| (v * SUB).round() as i64;
    let sx: [[i64; 2]; 3] = std::array::from_fn(|i| [snap(screen[i][0]), snap(screen[i][1])]);
    let area = (sx[1][0] - sx[0][0]) * (sx[2][1] - sx[0][1])
        - (sx[2][0] - sx[0][0]) * (sx[1][1] - sx[0][1]);
    if area <= 0 {
        return false;
    }
    let inverse_area = 1.0 / area as f32;
    let edge = |a: [i64; 2], b: [i64; 2], px: i64, py: i64| {
        (a[0] - px) * (b[1] - py) - (b[0] - px) * (a[1] - py)
    };
    let step = [
        (sx[1][1] - sx[2][1]) * SUB as i64,
        (sx[2][1] - sx[0][1]) * SUB as i64,
        (sx[0][1] - sx[1][1]) * SUB as i64,
    ];
    let first_x = (min_x as i64) * SUB as i64 + SUB as i64 / 2;
    for y in (min_y as u32)..=(max_y as u32) {
        let py = i64::from(y) * SUB as i64 + SUB as i64 / 2;
        let mut e = [
            edge(sx[1], sx[2], first_x, py),
            edge(sx[2], sx[0], first_x, py),
            edge(sx[0], sx[1], first_x, py),
        ];
        for x in (min_x as u32)..=(max_x as u32) {
            let (e0, e1, e2) = (e[0], e[1], e[2]);
            e[0] += step[0];
            e[1] += step[1];
            e[2] += step[2];
            let inside = |e: i64, owned: bool| e > 0 || (e == 0 && owned);
            if !(inside(e0, owns[0]) && inside(e1, owns[1]) && inside(e2, owns[2])) {
                continue;
            }
            let (w0, w1, w2) = (
                e0 as f32 * inverse_area,
                e1 as f32 * inverse_area,
                e2 as f32 * inverse_area,
            );
            let alpha = (w0 * screen[0][2] + w1 * screen[1][2] + w2 * screen[2][2]).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let depth = w0 * screen[0][3] + w1 * screen[1][3] + w2 * screen[2][3];
            target.blend(x, y, colour, alpha, depth);
            wrote = true;
        }
    }
    wrote
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::TextureHandle;
    use crate::overlay::Rect;

    fn vertex(x: f32, y: f32) -> DeviceVertex {
        DeviceVertex {
            x,
            y,
            depth: 0.5,
            reciprocal_w: 1.0,
            intensity: [256; 3],
            colour: [1, 2, 3, 255],
            fog: 255,
            u: 0.0,
            v: 0.0,
        }
    }

    /// A triangle wholly past the right or bottom edge draws nothing and
    /// does not index past the buffer: the device's clip removes it before
    /// the fill, and the fill's own inverted-box guard stands behind that.
    #[test]
    fn a_triangle_wholly_past_the_right_edge_draws_nothing_and_does_not_panic() {
        let mut fb = Framebuffer::new(32, 32);
        let mut stats = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut fb, &[]);
            device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &[vertex(64.0, 8.0), vertex(80.0, 24.0), vertex(72.0, 8.0)],
                },
                &mut stats,
            );
            device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &[vertex(8.0, 64.0), vertex(24.0, 64.0), vertex(16.0, 80.0)],
                },
                &mut stats,
            );
        }
        assert_eq!(stats.pixels_tested, 0);
        assert_eq!(stats.rasterised, 0);
        assert!(fb.depth.iter().all(|d| d.is_infinite()));
    }

    /// The viewport's depth range maps a vertex depth before the compare,
    /// so a face at depth 1 in a sliver at the near end still beats one at
    /// depth 0.5 in the full range.
    #[test]
    fn the_depth_range_puts_a_viewport_in_front() {
        let mut fb = Framebuffer::new(16, 16);
        let mut stats = DrawStats::default();
        let quad = |depth: f32, colour: [u8; 4]| -> [DeviceVertex; 4] {
            [
                DeviceVertex {
                    depth,
                    colour,
                    ..vertex(0.0, 0.0)
                },
                DeviceVertex {
                    depth,
                    colour,
                    ..vertex(0.0, 16.0)
                },
                DeviceVertex {
                    depth,
                    colour,
                    ..vertex(16.0, 16.0)
                },
                DeviceVertex {
                    depth,
                    colour,
                    ..vertex(16.0, 0.0)
                },
            ]
        };
        {
            let mut device = SoftwareDevice::new(&mut fb, &[]);
            device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &quad(0.5, [10, 10, 10, 255]),
                },
                &mut stats,
            );
            device.begin_viewport(Viewport {
                depth_range: (0.0, 0.01),
                ..Viewport::frame(16, 16)
            });
            device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &quad(1.0, [200, 200, 200, 255]),
                },
                &mut stats,
            );
            device.frame_boundary();
        }
        assert!(fb.colour.iter().all(|c| c[0] == 200), "{:?}", fb.colour[0]);
        assert!(fb.depth.iter().all(|d| (*d - 0.01).abs() < 1e-6));
    }

    /// A viewport draws into its rectangle of the frame and nowhere else,
    /// with vertices in its own pixels.
    #[test]
    fn a_viewport_offsets_and_clips_to_its_rectangle() {
        let mut fb = Framebuffer::new(32, 32);
        let mut stats = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut fb, &[]);
            device.begin_viewport(Viewport {
                rect: Rect::new(8, 8, 8, 8),
                clear_depth: true,
                ..Viewport::frame(32, 32)
            });
            // A quad far larger than the pane, in pane pixels.
            let big = [
                vertex(-40.0, -40.0),
                vertex(-40.0, 40.0),
                vertex(40.0, 40.0),
                vertex(40.0, -40.0),
            ];
            device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &big,
                },
                &mut stats,
            );
            device.frame_boundary();
        }
        let painted = fb.colour.iter().filter(|c| c[0] == 1).count();
        assert_eq!(painted, 64, "the pane and only the pane");
        assert_eq!(fb.colour[8 * 32 + 8][0], 1);
        assert_eq!(fb.colour[7 * 32 + 7][0], 0);
        assert_eq!(fb.colour[16 * 32 + 16][0], 0);
    }

    /// A layer composites premultiplied: an opaque texel replaces, a
    /// half-covered one adds its premultiplied colour to half of what was
    /// under it, and an uncovered one leaves the frame alone.
    #[test]
    fn a_layer_composites_premultiplied_over_the_frame() {
        let mut fb = Framebuffer::new(3, 1);
        fb.colour.fill([100, 100, 100, 255]);
        let mut layer = Framebuffer::new(3, 1);
        layer.clear_transparent();
        layer.colour[0] = [10, 20, 30, 255];
        layer.colour[1] = [50, 0, 0, 128];
        {
            let mut device = SoftwareDevice::new(&mut fb, &[]);
            device.overlay(&layer);
        }
        assert_eq!(fb.colour[0], [10, 20, 30, 255]);
        let kept = (100u32 * 127 / 255) as u8;
        assert_eq!(fb.colour[1], [50 + kept, kept, kept, 255]);
        assert_eq!(fb.colour[2], [100, 100, 100, 255]);
    }

    /// The device's remap is the table's own `apply`, and its HUD surface
    /// is the frame.
    #[test]
    fn the_remap_and_the_hud_surface_are_the_frame() {
        let mut base = [[0u8; 3]; 256];
        base[1] = [200, 0, 0];
        let mut display = base;
        display[1] = [0, 0, 200];
        let remap = PaletteRemap::new(base);
        let mut fb = Framebuffer::new(1, 1);
        fb.colour[0] = [190, 5, 5, 255];
        {
            let mut device = SoftwareDevice::new(&mut fb, &[]);
            device.remap(&remap, &display);
            let surface = device.hud_surface().expect("the frame");
            assert_eq!(surface.colour[0], [0, 0, 200, 255]);
        }
    }

    /// **A floored policy writes the depth of its opaque texels alone**
    /// (ADR 0150, a rotor's blades): every texel not wholly clear is drawn,
    /// and only those at least the floor's alpha leave the depth.
    #[test]
    fn a_floored_policy_writes_the_depth_of_its_opaque_texels_alone() {
        // A keyed image: its left texel a blade (alpha 230), its right a
        // faint disc (alpha 44).
        let image = Texture {
            width: 2,
            height: 1,
            mode_word: 3,
            texels: vec![[50, 50, 50, 230], [110, 110, 110, 44]],
        };
        let corner = |x: f32, y: f32, u: f32| DeviceVertex {
            u,
            v: 0.5,
            ..vertex(x, y)
        };
        let draw = |floor: u8| {
            let mut fb = Framebuffer::new(16, 16);
            let mut stats = DrawStats::default();
            {
                let mut device = SoftwareDevice::new(&mut fb, std::slice::from_ref(&image));
                device.submit(
                    Submission {
                        mode: Mode::TexturedBlended,
                        texture: Some(TextureHandle(0)),
                        depth: DepthPolicy {
                            write_floor: floor,
                            ..DepthPolicy::FACE
                        },
                        shading: VertexShading::Flat,
                        vertices: &[
                            corner(0.0, 0.0, 0.0),
                            corner(0.0, 16.0, 0.0),
                            corner(16.0, 16.0, 1.0),
                            corner(16.0, 0.0, 1.0),
                        ],
                    },
                    &mut stats,
                );
            }
            fb
        };
        // Row 8: the blade's half is columns 0..8, the disc's 8..16.
        let floored = draw(200);
        let row = |fb: &Framebuffer, x: usize| (fb.colour[8 * 16 + x], fb.depth[8 * 16 + x]);
        for x in 0..16 {
            let (colour, depth) = row(&floored, x);
            assert_ne!(colour, [0, 0, 0, 0], "column {x} drawn");
            if x < 8 {
                assert!(
                    (depth - 0.5).abs() < 1e-6,
                    "column {x}: the blade writes, {depth}"
                );
            } else {
                assert!(
                    depth.is_infinite(),
                    "column {x}: the disc does not, {depth}"
                );
            }
        }
        // No floor: every drawn texel writes, as before.
        let whole = draw(0);
        for x in 0..16 {
            assert!((row(&whole, x).1 - 0.5).abs() < 1e-6, "column {x}");
            assert_eq!(
                row(&whole, x).0,
                row(&floored, x).0,
                "column {x}: the same colour"
            );
        }
    }

    /// A textured submission whose handle names no image draws nothing
    /// rather than a fallback the archive does not supply.
    #[test]
    fn an_unresolved_texture_handle_draws_nothing() {
        let mut fb = Framebuffer::new(8, 8);
        let mut stats = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut fb, &[]);
            device.submit(
                Submission {
                    mode: Mode::TexturedOpaque,
                    texture: Some(TextureHandle(3)),
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &[vertex(0.0, 0.0), vertex(0.0, 8.0), vertex(8.0, 8.0)],
                },
                &mut stats,
            );
        }
        assert_eq!(stats.pixels_written, 0);
    }
}
