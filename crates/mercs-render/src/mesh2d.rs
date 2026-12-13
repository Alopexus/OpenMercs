//! Coloured, textured triangles into a 2D layer: the shell's toolkit output,
//! rasterised on the CPU.
//!
//! The campaign plan's Route A ([ADR 0021](../../../docs/decisions/0021-the-shell-ui-system.md)):
//! the toolkit tessellates a screen into meshes of screen-space triangles
//! with a colour and a texel pair per corner, and this module draws them
//! into the same premultiplied overlay layer the HUD draws into, so a
//! device composites the shell exactly as it composites the HUD, once a
//! frame, on both backends. Nothing here knows the toolkit; the client
//! converts its meshes into [`MeshVertex`]s.
//!
//! **Everything is premultiplied.** A vertex colour, a texel, and the layer
//! itself all carry colour already multiplied by their alpha, which is what
//! the toolkit hands out and what [`Device::overlay`] composites. The
//! product of two premultiplied colours is premultiplied, so a texel
//! modulated by a vertex colour needs no unpremultiply, and source-over is
//! `source + destination * (1 - source alpha)` in every channel, alpha
//! included.
//!
//! **It writes colour and never depth**, like [`crate::overlay::Overlay`],
//! and for the same reason: a frame's coverage is a measurement of its
//! geometry.
//!
//! **Half-open spans**, so a pixel on the diagonal two triangles share
//! belongs to one of them: a pixel is inside when its centre lies in
//! `[left, right)` on its row and the row lies in `[top, bottom)`. The
//! toolkit draws every rectangle as two triangles, and a translucent panel
//! would show its diagonal if the edge were blended twice. The software
//! device's own translucent fans keep the same property with the top-left
//! rule for the same reason.
//!
//! **Bilinear texel sampling, clamped.** The toolkit's font atlas is drawn
//! at its own pixel size and expects a bilinear fetch across a glyph's
//! anti-aliased edge; a nearest fetch reads as broken text at any scale
//! but one. Coordinates outside the image clamp to its edge rather than
//! wrapping, because an atlas has nothing on the far side of its border.
//!
//! [`Device::overlay`]: crate::device::Device::overlay

use crate::overlay::Rect;
use crate::raster::Framebuffer;

/// One corner of a toolkit triangle: a screen position in pixels, a texel
/// pair normalised over the texture, and a premultiplied colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshVertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    /// Premultiplied RGBA.
    pub colour: [u8; 4],
}

/// A texture the toolkit uploaded: premultiplied RGBA, row-major from the
/// top, exactly `width * height` texels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshTexture {
    pub width: u32,
    pub height: u32,
    pub texels: Vec<[u8; 4]>,
}

impl MeshTexture {
    /// An image of one premultiplied colour.
    #[must_use]
    pub fn solid(width: u32, height: u32, colour: [u8; 4]) -> Self {
        Self {
            width,
            height,
            texels: vec![colour; width as usize * height as usize],
        }
    }

    /// Write a rectangle of texels at `(x, y)`: a toolkit's patch update to
    /// an atlas it already uploaded. A patch that runs past the image is
    /// clipped rather than refused.
    pub fn write(&mut self, x: u32, y: u32, width: u32, height: u32, texels: &[[u8; 4]]) {
        for row in 0..height {
            let ty = y + row;
            if ty >= self.height {
                break;
            }
            for column in 0..width {
                let tx = x + column;
                if tx >= self.width {
                    break;
                }
                let Some(&texel) = texels.get((row * width + column) as usize) else {
                    return;
                };
                self.texels[(ty * self.width + tx) as usize] = texel;
            }
        }
    }

    fn texel(&self, x: i32, y: i32) -> [f32; 4] {
        let x = x.clamp(0, self.width as i32 - 1) as usize;
        let y = y.clamp(0, self.height as i32 - 1) as usize;
        self.texels[y * self.width as usize + x].map(f32::from)
    }

    /// The premultiplied colour at a normalised texel pair, bilinearly
    /// filtered between the four nearest texel centres and clamped at the
    /// image's edges.
    #[must_use]
    pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let x = u * self.width as f32 - 0.5;
        let y = v * self.height as f32 - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let (x0, y0) = (x0 as i32, y0 as i32);
        let a = self.texel(x0, y0);
        let b = self.texel(x0 + 1, y0);
        let c = self.texel(x0, y0 + 1);
        let d = self.texel(x0 + 1, y0 + 1);
        let mut out = [0.0; 4];
        for channel in 0..4 {
            let top = a[channel] + (b[channel] - a[channel]) * fx;
            let bottom = c[channel] + (d[channel] - c[channel]) * fx;
            out[channel] = top + (bottom - top) * fy;
        }
        out
    }
}

/// What a draw did, for an instrument: triangles rasterised, and the
/// fragments tested against their triangle and written.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MeshStats {
    pub triangles: u64,
    pub tested: u64,
    pub written: u64,
}

/// Rasterise an indexed triangle list into the target, clipped to `clip`
/// and to the target, with the texture modulated by the vertex colour where
/// one is given and the vertex colour alone where none is. Either winding
/// is accepted, since the toolkit is not consistent about it.
///
/// **Scanlines, not bounding boxes.** Each pixel row's span is found from
/// the triangle's edges, so the fragments tested are the fragments inside
/// it; a bounding-box walk tested nine for every one it wrote on the spike
/// screen, and cost thirty milliseconds at 960 by 600. Attributes step
/// along the span rather than being solved per pixel.
///
/// **A solid triangle samples its texel once.** The toolkit draws every
/// untextured shape against one white texel of its atlas, so without this
/// every panel would be bilinearly fetched per fragment for a constant.
pub fn draw_triangles(
    target: &mut Framebuffer,
    clip: Rect,
    texture: Option<&MeshTexture>,
    vertices: &[MeshVertex],
    indices: &[u32],
) -> MeshStats {
    let mut stats = MeshStats::default();
    let left = clip.x.max(0);
    let top = clip.y.max(0);
    let right = (clip.x + clip.width).min(target.width as i32);
    let bottom = (clip.y + clip.height).min(target.height as i32);
    if left >= right || top >= bottom {
        return stats;
    }
    for triangle in indices.chunks_exact(3) {
        let (Some(a), Some(b), Some(c)) = (
            vertices.get(triangle[0] as usize),
            vertices.get(triangle[1] as usize),
            vertices.get(triangle[2] as usize),
        ) else {
            continue;
        };
        let area = edge(a, b, c.x, c.y);
        if area == 0.0 || !area.is_finite() {
            continue;
        }
        stats.triangles += 1;
        // Sort the corners by y; the rows between the top and the bottom
        // corner are the triangle's, half-open at the bottom so a row on a
        // shared horizontal edge belongs to one triangle.
        let mut corners = [a, b, c];
        corners.sort_by(|p, q| p.y.total_cmp(&q.y));
        let [v0, v1, v2] = corners;
        let first_row = ((v0.y - 0.5).ceil() as i32).max(top);
        let last_row = ((v2.y - 0.5).ceil() as i32).min(bottom);
        if first_row >= last_row {
            continue;
        }
        // The barycentric weights are affine in x, so a span needs the
        // weights at its first pixel and their step per pixel.
        let inverse_area = 1.0 / area;
        let dl0_dx = (b.y - c.y) * inverse_area;
        let dl1_dx = (c.y - a.y) * inverse_area;
        let solid_texel = texture.and_then(|t| {
            (a.u == b.u && b.u == c.u && a.v == b.v && b.v == c.v).then(|| t.sample(a.u, a.v))
        });
        let flat_colour = a.colour == b.colour && b.colour == c.colour;
        // A flat triangle over one texel, or over none, is one colour: the
        // panels and the text backgrounds, which are most of the fragments.
        let constant = (flat_colour && (texture.is_none() || solid_texel.is_some())).then(|| {
            let mut colour = a.colour.map(f32::from);
            if let Some(texel) = solid_texel {
                for (out, t) in colour.iter_mut().zip(texel) {
                    *out = *out * t / 255.0;
                }
            }
            colour.map(|c| (c + 0.5).clamp(0.0, 255.0) as u8)
        });
        for row in first_row..last_row {
            let py = row as f32 + 0.5;
            // The span's ends on this row: the long edge v0-v2 on one side,
            // and v0-v1 or v1-v2 on the other.
            let long = x_at(v0, v2, py);
            let short = if py < v1.y {
                x_at(v0, v1, py)
            } else {
                x_at(v1, v2, py)
            };
            let (span_left, span_right) = if long < short {
                (long, short)
            } else {
                (short, long)
            };
            // Pixels whose centres lie in the half-open span, so an edge two
            // triangles share gives its pixels to one of them.
            let x_start = ((span_left - 0.5).ceil() as i32).max(left);
            let x_end = ((span_right - 0.5).ceil() as i32).min(right);
            if x_start >= x_end {
                continue;
            }
            let px = x_start as f32 + 0.5;
            let mut l0 = edge(b, c, px, py) * inverse_area;
            let mut l1 = edge(c, a, px, py) * inverse_area;
            let row_base = row as usize * target.width as usize;
            if let Some(source) = constant {
                let span = (x_end - x_start) as u64;
                stats.tested += span;
                if source != [0, 0, 0, 0] {
                    for texel in
                        &mut target.colour[row_base + x_start as usize..row_base + x_end as usize]
                    {
                        blend_premultiplied(texel, source);
                    }
                    stats.written += span;
                }
                continue;
            }
            for x in x_start..x_end {
                stats.tested += 1;
                let l2 = 1.0 - l0 - l1;
                let mut colour = [0.0f32; 4];
                if flat_colour {
                    colour = a.colour.map(f32::from);
                } else {
                    for (channel, out) in colour.iter_mut().enumerate() {
                        *out = f32::from(a.colour[channel]) * l0
                            + f32::from(b.colour[channel]) * l1
                            + f32::from(c.colour[channel]) * l2;
                    }
                }
                if let Some(texel) = solid_texel {
                    for (out, t) in colour.iter_mut().zip(texel) {
                        *out = *out * t / 255.0;
                    }
                } else if let Some(texture) = texture {
                    let u = a.u * l0 + b.u * l1 + c.u * l2;
                    let v = a.v * l0 + b.v * l1 + c.v * l2;
                    let texel = texture.sample(u, v);
                    for (out, t) in colour.iter_mut().zip(texel) {
                        *out = *out * t / 255.0;
                    }
                }
                let source = colour.map(|c| (c + 0.5).clamp(0.0, 255.0) as u8);
                if source != [0, 0, 0, 0] {
                    blend_premultiplied(&mut target.colour[row_base + x as usize], source);
                    stats.written += 1;
                }
                l0 += dl0_dx;
                l1 += dl1_dx;
            }
        }
    }
    stats
}

/// Composite a premultiplied layer over the target, texel for texel, where
/// the layer covers anything: what a device does with the 2D layer, done
/// here so a shell screen painted once can be laid over every frame after
/// it without being painted again. Returns the texels it touched.
pub fn composite(target: &mut Framebuffer, layer: &Framebuffer) -> u64 {
    let width = target.width.min(layer.width) as usize;
    let height = target.height.min(layer.height) as usize;
    let mut touched = 0;
    for y in 0..height {
        let from = y * layer.width as usize;
        let to = y * target.width as usize;
        for x in 0..width {
            let texel = layer.colour[from + x];
            if texel[3] == 0 && texel == [0, 0, 0, 0] {
                continue;
            }
            blend_premultiplied(&mut target.colour[to + x], texel);
            touched += 1;
        }
    }
    touched
}

/// Premultiplied source-over into one texel, alpha included.
fn blend_premultiplied(under: &mut [u8; 4], source: [u8; 4]) {
    if source[3] == 255 {
        *under = source;
        return;
    }
    let keep = 255 - u32::from(source[3]);
    let mix = |s: u8, d: u8| (u32::from(s) + u32::from(d) * keep / 255).min(255) as u8;
    *under = [
        mix(source[0], under[0]),
        mix(source[1], under[1]),
        mix(source[2], under[2]),
        mix(source[3], under[3]),
    ];
}

/// Where the edge `p -> q` crosses the row at `y`; the edge's own x when
/// it is horizontal, which a caller only asks on a row it spans.
fn x_at(p: &MeshVertex, q: &MeshVertex, y: f32) -> f32 {
    if q.y == p.y {
        return p.x.min(q.x);
    }
    p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y)
}

/// The edge function of `a -> b` at a point: positive on one side, zero on
/// the edge, twice the signed area for the triangle's third corner.
fn edge(a: &MeshVertex, b: &MeshVertex, x: f32, y: f32) -> f32 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(x: f32, y: f32, colour: [u8; 4]) -> MeshVertex {
        MeshVertex {
            x,
            y,
            u: 0.0,
            v: 0.0,
            colour,
        }
    }

    fn full(target: &Framebuffer) -> Rect {
        Rect::new(0, 0, target.width as i32, target.height as i32)
    }

    fn covered(target: &Framebuffer) -> usize {
        target.colour.iter().filter(|c| c[3] > 0).count()
    }

    /// A rectangle as two triangles covers every pixel of its area exactly
    /// once, whichever way the triangles wind.
    #[test]
    fn a_quad_covers_its_area_once_under_either_winding() {
        for flip in [false, true] {
            let mut target = Framebuffer::new(16, 16);
            target.clear_transparent();
            let white = [255, 255, 255, 255];
            let corners = [
                vertex(2.0, 3.0, white),
                vertex(10.0, 3.0, white),
                vertex(10.0, 9.0, white),
                vertex(2.0, 9.0, white),
            ];
            let indices: [u32; 6] = if flip {
                [0, 2, 1, 0, 3, 2]
            } else {
                [0, 1, 2, 0, 2, 3]
            };
            let clip = full(&target);
            let stats = draw_triangles(&mut target, clip, None, &corners, &indices);
            assert_eq!(stats.triangles, 2);
            assert_eq!(covered(&target), 8 * 6, "flip {flip}");
            assert_eq!(stats.written, 8 * 6, "flip {flip}");
        }
    }

    /// The shared diagonal is blended once: a half-transparent quad over
    /// a transparent layer leaves every covered pixel at the same value.
    #[test]
    fn the_shared_diagonal_is_not_blended_twice() {
        let mut target = Framebuffer::new(16, 16);
        target.clear_transparent();
        let half = [128, 128, 128, 128];
        let corners = [
            vertex(1.0, 1.0, half),
            vertex(13.0, 1.0, half),
            vertex(13.0, 13.0, half),
            vertex(1.0, 13.0, half),
        ];
        let clip = full(&target);
        draw_triangles(&mut target, clip, None, &corners, &[0, 1, 2, 0, 2, 3]);
        let values: std::collections::HashSet<[u8; 4]> =
            target.colour.iter().copied().filter(|c| c[3] > 0).collect();
        assert_eq!(values, [half].into_iter().collect());
        assert_eq!(covered(&target), 12 * 12);
    }

    /// Premultiplied source-over: half grey over opaque white is
    /// three-quarters white, and the coverage stays full.
    #[test]
    fn premultiplied_source_over_composes_over_an_opaque_frame() {
        let mut target = Framebuffer::new(4, 4);
        target.clear([255, 255, 255, 255]);
        let half = [128, 128, 128, 128];
        let corners = [
            vertex(0.0, 0.0, half),
            vertex(4.0, 0.0, half),
            vertex(4.0, 4.0, half),
            vertex(0.0, 4.0, half),
        ];
        let clip = full(&target);
        draw_triangles(&mut target, clip, None, &corners, &[0, 1, 2, 0, 2, 3]);
        let expected = (128 + 255 * 127 / 255) as u8;
        assert_eq!(target.colour[5], [expected, expected, expected, 255]);
    }

    /// A textured quad reads its texels where its texel pairs say, and the
    /// vertex colour modulates them.
    #[test]
    fn a_texture_is_sampled_and_modulated() {
        let mut texture = MeshTexture::solid(2, 2, [0, 0, 0, 0]);
        texture.write(
            0,
            0,
            2,
            2,
            &[
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
                [255, 255, 255, 255],
            ],
        );
        let mut target = Framebuffer::new(8, 8);
        target.clear_transparent();
        let white = [255, 255, 255, 255];
        let mut corners = [
            vertex(0.0, 0.0, white),
            vertex(8.0, 0.0, white),
            vertex(8.0, 8.0, white),
            vertex(0.0, 8.0, white),
        ];
        corners[1].u = 1.0;
        corners[2].u = 1.0;
        corners[2].v = 1.0;
        corners[3].v = 1.0;
        let clip = full(&target);
        draw_triangles(
            &mut target,
            clip,
            Some(&texture),
            &corners,
            &[0, 1, 2, 0, 2, 3],
        );
        // The corner pixels sit inside a texel's clamped region.
        assert_eq!(target.colour[0], [255, 0, 0, 255]);
        assert_eq!(target.colour[7], [0, 255, 0, 255]);
        assert_eq!(target.colour[7 * 8], [0, 0, 255, 255]);
        assert_eq!(target.colour[63], [255, 255, 255, 255]);
        // Modulated by a half-grey vertex colour, the red corner halves.
        let mut target = Framebuffer::new(8, 8);
        target.clear_transparent();
        for corner in &mut corners {
            corner.colour = [128, 128, 128, 255];
        }
        let clip = full(&target);
        draw_triangles(
            &mut target,
            clip,
            Some(&texture),
            &corners,
            &[0, 1, 2, 0, 2, 3],
        );
        assert_eq!(target.colour[0], [128, 0, 0, 255]);
    }

    /// The clip rectangle holds, and so does the target's edge.
    #[test]
    fn the_clip_rectangle_and_the_frame_edge_hold() {
        let mut target = Framebuffer::new(8, 8);
        target.clear_transparent();
        let white = [255, 255, 255, 255];
        let corners = [
            vertex(-4.0, -4.0, white),
            vertex(20.0, -4.0, white),
            vertex(20.0, 20.0, white),
            vertex(-4.0, 20.0, white),
        ];
        let stats = draw_triangles(
            &mut target,
            Rect::new(2, 2, 3, 3),
            None,
            &corners,
            &[0, 1, 2, 0, 2, 3],
        );
        assert_eq!(covered(&target), 9);
        assert_eq!(stats.written, 9);
        for y in 0..8 {
            for x in 0..8 {
                let inside = (2..5).contains(&x) && (2..5).contains(&y);
                assert_eq!(target.colour[y * 8 + x][3] > 0, inside, "({x}, {y})");
            }
        }
    }

    /// A painted layer laid over a frame composes premultiplied, and an
    /// untouched texel of the layer leaves the frame alone.
    #[test]
    fn a_layer_composites_over_a_frame_where_it_covers() {
        let mut frame = Framebuffer::new(4, 4);
        frame.clear([255, 255, 255, 255]);
        let mut layer = Framebuffer::new(4, 4);
        layer.clear_transparent();
        layer.colour[0] = [0, 0, 0, 255];
        layer.colour[1] = [128, 128, 128, 128];
        assert_eq!(composite(&mut frame, &layer), 2);
        assert_eq!(frame.colour[0], [0, 0, 0, 255]);
        let expected = (128 + 255 * 127 / 255) as u8;
        assert_eq!(frame.colour[1], [expected, expected, expected, 255]);
        assert_eq!(frame.colour[2], [255, 255, 255, 255]);
    }

    /// Bilinear sampling lands on a texel's own colour at its centre and
    /// halfway between two texels' colours between them.
    #[test]
    fn sampling_is_bilinear_and_clamped() {
        let texture = MeshTexture {
            width: 2,
            height: 1,
            texels: vec![[0, 0, 0, 255], [200, 0, 0, 255]],
        };
        assert_eq!(texture.sample(0.25, 0.5), [0.0, 0.0, 0.0, 255.0]);
        assert_eq!(texture.sample(0.75, 0.5), [200.0, 0.0, 0.0, 255.0]);
        assert_eq!(texture.sample(0.5, 0.5), [100.0, 0.0, 0.0, 255.0]);
        assert_eq!(texture.sample(-3.0, 9.0), [0.0, 0.0, 0.0, 255.0]);
        assert_eq!(texture.sample(3.0, -9.0), [200.0, 0.0, 0.0, 255.0]);
    }
}
