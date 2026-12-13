//! Laid-out shapes and directional noise: the vocabulary of made things.
//!
//! The ground recipes are all scattered and fractal; a metal plate, a road and
//! a launcher face are drawn. [`Shapes`] is a list of lines, rectangles,
//! ellipses and rows of dots, placed in tile units, each read through a
//! profile (flat paint, a bevel, a rounded rib or rivet, or the band along its
//! edge), so a recipe can lay panel seams, ribs, rivets, bores, frames and
//! road markings where they belong. [`Streaks`] is fractal noise whose cells
//! are longer along one axis than the other: brushed metal, rain-run grime,
//! wavy camouflage bands.
//!
//! Both repeat once per tile, like every other pattern: a shape that crosses
//! the tile's edge carries on from the opposite edge, and the streaks'
//! lattice is a whole number of cells along each axis. Both are made with
//! basic arithmetic and `sqrt` only (see [`crate::noise`]).

use serde::{Deserialize, Serialize};

use crate::noise::{lerp, mix, salt, saturate, smoothstep};
use crate::recipe::RecipeError;

/// How a shape's inside is read into a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    /// 1 inside, 0 outside, the edge antialiased over `soft`: paint, a
    /// marking, a hole.
    #[default]
    Flat,
    /// Rising in a straight ramp from the edge to 1 at `width` inside: a
    /// chamfered plate, a vee groove, a pyramid stud.
    Bevel,
    /// A quarter circle from the edge to 1 at `width` inside: a rounded rib,
    /// a rivet's dome, a pipe.
    Round,
    /// 1 on the outline itself, falling to 0 at `width` either side: where
    /// paint wears and grime gathers.
    Edge,
}

/// A list of shapes, read through one profile. The value is the highest
/// any shape gives; the tone is that shape's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shapes {
    pub shapes: Vec<Shape>,
    #[serde(default)]
    pub profile: Profile,
    /// The profile's width, in tiles: the bevel's run, the rib's radius, the
    /// edge band's half width. Ignored by `flat`.
    #[serde(default)]
    pub width: f32,
    /// The antialiased edge, in tiles.
    #[serde(default = "soft")]
    pub soft: f32,
}

fn soft() -> f32 {
    0.0015
}

/// One shape, in tile units, `[0, 1]` across the tile with y running down
/// the image. Exactly one of `line`, `rect`, `disc` and `dots` is given.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// A straight stroke from `[x0, y0]` to `[x1, y1]`, `width` across, with
    /// square ends that reach `width / 2` past each point (or round ones).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<[f32; 4]>,
    /// An axis-aligned rectangle from `[x0, y0]` to `[x1, y1]`, its corners
    /// rounded by `round`; with a `width`, only its outline, that wide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<[f32; 4]>,
    /// An ellipse centred at `[x, y]` with `radius` `[rx, ry]`; with a
    /// `width`, only its outline, that wide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disc: Option<[f32; 2]>,
    /// `count` round dots of `radius` evenly spaced from `[x0, y0]` to
    /// `[x1, y1]`, ends included: a row of rivets or studs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dots: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<[f32; 2]>,
    /// A line's ends rounded, or a rectangle's corners, in tiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// The tone the shape picks from the layer's ramp; 0 when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<f32>,
}

/// The most shapes a pattern may hold: every texel reads every shape near it.
const MOST_SHAPES: usize = 512;

impl Shapes {
    /// Check the shapes' numbers.
    ///
    /// # Errors
    ///
    /// The first shape that is malformed or out of range.
    pub fn check(&self, at: &str) -> Result<(), RecipeError> {
        let fail = |message: String| Err(RecipeError(format!("{at}: {message}")));
        if self.shapes.is_empty() || self.shapes.len() > MOST_SHAPES {
            return fail(format!("1 to {MOST_SHAPES} shapes"));
        }
        if !in_range(self.width, 0.0, 0.5) || !in_range(self.soft, 0.0, 0.05) {
            return fail("width in [0, 0.5] and soft in [0, 0.05] tiles".into());
        }
        if self.profile != Profile::Flat && self.width <= 0.0 {
            return fail("a bevel, round or edge profile needs a width".into());
        }
        for (i, shape) in self.shapes.iter().enumerate() {
            let kinds = [
                shape.line.is_some(),
                shape.rect.is_some(),
                shape.disc.is_some(),
                shape.dots.is_some(),
            ];
            if kinds.iter().filter(|k| **k).count() != 1 {
                return fail(format!("shape {i}: exactly one of line, rect, disc, dots"));
            }
            let points = shape
                .line
                .or(shape.rect)
                .or(shape.dots)
                .map_or_else(|| shape.disc.unwrap_or_default().to_vec(), |p| p.to_vec());
            if points.iter().any(|p| !in_range(*p, -1.0, 2.0)) {
                return fail(format!("shape {i}: points in [-1, 2] tiles"));
            }
            if let Some(rect) = shape.rect
                && (rect[0] > rect[2] || rect[1] > rect[3])
            {
                return fail(format!("shape {i}: a rect runs from its low corner"));
            }
            let width_ok = shape.width.is_none_or(|w| in_range(w, 0.0, 0.5));
            let radius_ok = shape
                .radius
                .is_none_or(|r| r.iter().all(|r| in_range(*r, 0.0, 0.5)));
            let round_ok = shape.round.is_none_or(|r| in_range(r, 0.0, 0.25));
            let tone_ok = shape.tone.is_none_or(|t| in_range(t, 0.0, 1.0));
            if !(width_ok && radius_ok && round_ok && tone_ok) {
                return fail(format!(
                    "shape {i}: width and radius in [0, 0.5], round in [0, 0.25], tone in [0, 1]"
                ));
            }
            let needs = |ok: bool, what: &str| {
                if ok {
                    Ok(())
                } else {
                    Err(RecipeError(format!("{at}: shape {i}: {what}")))
                }
            };
            if shape.line.is_some() {
                needs(shape.width.is_some(), "a line needs a width")?;
            }
            if shape.disc.is_some() || shape.dots.is_some() {
                needs(shape.radius.is_some(), "a disc or dots need a radius")?;
            }
            if shape.dots.is_some() {
                needs(
                    shape.count.is_some_and(|c| (1..=256).contains(&c)),
                    "dots need a count of 1 to 256",
                )?;
            }
        }
        Ok(())
    }

    /// The value and tone at `(u, v)`: the highest any shape gives, wrapping
    /// across the tile's edges.
    #[must_use]
    pub fn sample(&self, u: f32, v: f32) -> (f32, f32) {
        // Into the tile first: every shape lies within a tile of it, so its
        // copies one tile either way are the only ones that can reach.
        let (u, v) = (u - u.floor(), v - v.floor());
        let reach = self.reach();
        let mut best = (0.0f32, 0.0f32);
        for shape in &self.shapes {
            let bounds = shape.bounds(reach);
            for dy in [0.0f32, -1.0, 1.0] {
                let y = v + dy;
                if y < bounds[1] || y > bounds[3] {
                    continue;
                }
                for dx in [0.0f32, -1.0, 1.0] {
                    let x = u + dx;
                    if x < bounds[0] || x > bounds[2] {
                        continue;
                    }
                    let value = self.read(shape.distance(x, y));
                    if value > best.0 {
                        best = (value, shape.tone.unwrap_or(0.0));
                    }
                }
            }
        }
        best
    }

    /// How far outside a shape its profile still gives a value.
    fn reach(&self) -> f32 {
        match self.profile {
            Profile::Edge => self.width + self.soft,
            _ => self.soft,
        }
    }

    /// A signed distance (negative inside) read through the profile.
    fn read(&self, d: f32) -> f32 {
        let inside = -d;
        match self.profile {
            Profile::Flat => smoothstep(-self.soft, self.soft, inside),
            Profile::Bevel => saturate(inside / self.width),
            Profile::Round => {
                let t = 1.0 - saturate(inside / self.width);
                if inside <= 0.0 {
                    0.0
                } else {
                    (1.0 - t * t).sqrt()
                }
            }
            Profile::Edge => 1.0 - smoothstep(0.0, self.width, d.abs()),
        }
    }
}

impl Shape {
    /// The box, in tiles, outside which the shape gives nothing, grown by
    /// `reach`.
    fn bounds(&self, reach: f32) -> [f32; 4] {
        let grow = |b: [f32; 4], by: f32| [b[0] - by, b[1] - by, b[2] + by, b[3] + by];
        let span = |p: [f32; 4]| {
            [
                p[0].min(p[2]),
                p[1].min(p[3]),
                p[0].max(p[2]),
                p[1].max(p[3]),
            ]
        };
        let width = self.width.unwrap_or(0.0);
        let radius = self.radius.unwrap_or([0.0; 2]);
        if let Some(line) = self.line {
            grow(span(line), width + reach)
        } else if let Some(rect) = self.rect {
            grow(rect, width + reach)
        } else if let Some(dots) = self.dots {
            grow(span(dots), radius[0].max(radius[1]) + reach)
        } else {
            let c = self.disc.unwrap_or_default();
            [
                c[0] - radius[0] - width - reach,
                c[1] - radius[1] - width - reach,
                c[0] + radius[0] + width + reach,
                c[1] + radius[1] + width + reach,
            ]
        }
    }

    /// The signed distance from `(x, y)` to the shape, in tiles: negative
    /// inside.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let round = self.round.unwrap_or(0.0);
        if let Some([x0, y0, x1, y1]) = self.line {
            let half = 0.5 * self.width.unwrap_or(0.0);
            let (dx, dy) = (x1 - x0, y1 - y0);
            let length = (dx * dx + dy * dy).sqrt();
            let (ax, ay) = if length > 1e-6 {
                (dx / length, dy / length)
            } else {
                (1.0, 0.0)
            };
            let (px, py) = (x - 0.5 * (x0 + x1), y - 0.5 * (y0 + y1));
            let along = px * ax + py * ay;
            let across = -px * ay + py * ax;
            if self.round.is_some() {
                // A capsule: the distance to the segment, less the half width.
                let t = along.clamp(-0.5 * length, 0.5 * length);
                let (ex, ey) = (along - t, across);
                (ex * ex + ey * ey).sqrt() - half
            } else {
                box_distance(along, across, 0.5 * length + half, half, 0.0)
            }
        } else if let Some([x0, y0, x1, y1]) = self.rect {
            let (cx, cy) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
            let d = box_distance(x - cx, y - cy, 0.5 * (x1 - x0), 0.5 * (y1 - y0), round);
            outline(d, self.width)
        } else if let Some([x0, y0, x1, y1]) = self.dots {
            let count = self.count.unwrap_or(1).max(1);
            let r = self.radius.unwrap_or([0.0; 2])[0];
            let (dx, dy) = (x1 - x0, y1 - y0);
            if count == 1 {
                let (px, py) = (x - 0.5 * (x0 + x1), y - 0.5 * (y0 + y1));
                return (px * px + py * py).sqrt() - r;
            }
            let steps = (count - 1) as f32;
            let length2 = dx * dx + dy * dy;
            let t = if length2 > 1e-12 {
                ((x - x0) * dx + (y - y0) * dy) / length2
            } else {
                0.0
            };
            let nearest = (t * steps + 0.5).floor().clamp(0.0, steps);
            let (px, py) = (x0 + dx * nearest / steps, y0 + dy * nearest / steps);
            let (ex, ey) = (x - px, y - py);
            (ex * ex + ey * ey).sqrt() - r
        } else {
            let c = self.disc.unwrap_or_default();
            let r = self.radius.unwrap_or([0.0; 2]);
            let (rx, ry) = (r[0].max(1e-6), r[1].max(1e-6));
            let (qx, qy) = ((x - c[0]) / rx, (y - c[1]) / ry);
            // An ellipse's distance, to first order: exact on a circle.
            let d = ((qx * qx + qy * qy).sqrt() - 1.0) * rx.min(ry);
            outline(d, self.width)
        }
    }
}

/// With a width, a filled shape's distance becomes its outline's.
fn outline(d: f32, width: Option<f32>) -> f32 {
    match width {
        Some(w) => d.abs() - 0.5 * w,
        None => d,
    }
}

/// The signed distance to a box of half extents `(hx, hy)` about the origin,
/// its corners rounded by `round`.
fn box_distance(x: f32, y: f32, hx: f32, hy: f32, round: f32) -> f32 {
    let round = round.min(hx).min(hy).max(0.0);
    let qx = x.abs() - hx + round;
    let qy = y.abs() - hy + round;
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - round
}

fn in_range(value: f32, low: f32, high: f32) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

/// Fractal noise stretched along one axis: `scale` cells across x and y,
/// each a whole number so it tiles; `[1, 24]` gives streaks running down the
/// image, `[24, 1]` bands running across it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Streaks {
    pub scale: [u32; 2],
    #[serde(default = "four")]
    pub octaves: u32,
    #[serde(default = "half")]
    pub gain: f32,
    /// Domain warp, in tiles, by an isotropic noise `warp_scale` cells
    /// across: wavy bands and wandering runs.
    #[serde(default)]
    pub warp: f32,
    #[serde(default = "four")]
    pub warp_scale: u32,
    #[serde(default = "one")]
    pub contrast: f32,
}

fn four() -> u32 {
    4
}

fn half() -> f32 {
    0.5
}

fn one() -> f32 {
    1.0
}

impl Streaks {
    /// Check the lattice and the numbers.
    ///
    /// # Errors
    ///
    /// The first out of range.
    pub fn check(&self, at: &str, most_cells: u32) -> Result<(), RecipeError> {
        let fits = |n: u32| {
            n >= 1
                && u64::from(n) << self.octaves.saturating_sub(1).min(20) <= u64::from(most_cells)
        };
        if !(1..=12).contains(&self.octaves) || !self.scale.iter().all(|n| fits(*n)) {
            return Err(RecipeError(format!(
                "{at}: scale and octaves must stay within {most_cells} cells, 1 to 12 octaves"
            )));
        }
        if !(1..=most_cells).contains(&self.warp_scale) {
            return Err(RecipeError(format!("{at}: warp_scale 1 to {most_cells}")));
        }
        for (value, low, high, what) in [
            (self.gain, 0.0, 1.0, "gain"),
            (self.warp, 0.0, 1.0, "warp"),
            (self.contrast, 0.0, 16.0, "contrast"),
        ] {
            if !in_range(value, low, high) {
                return Err(RecipeError(format!(
                    "{at}: {what} {value} is outside [{low}, {high}]"
                )));
            }
        }
        Ok(())
    }

    /// The value in `[0, 1]` at `(u, v)`.
    #[must_use]
    pub fn sample(&self, u: f32, v: f32, seed: u32) -> f32 {
        let (u, v) = if self.warp > 0.0 {
            let du = crate::noise::fbm(u, v, self.warp_scale, 4, 0.5, salt(seed, 0x7374_7275));
            let dv = crate::noise::fbm(u, v, self.warp_scale, 4, 0.5, salt(seed, 0x7374_7276));
            (u + self.warp * du, v + self.warp * dv)
        } else {
            (u, v)
        };
        let mut sum = 0.0;
        let mut amplitude = 1.0;
        let mut total = 0.0;
        for octave in 0..self.octaves.max(1) {
            let step = 1u32 << octave.min(16);
            let (px, py) = (
                self.scale[0].max(1).saturating_mul(step),
                self.scale[1].max(1).saturating_mul(step),
            );
            sum += amplitude * gradient2(u, v, px, py, salt(seed, octave));
            total += amplitude;
            amplitude *= self.gain;
        }
        saturate(0.5 + 0.5 * (sum / total) * self.contrast)
    }
}

/// Sixteen unit gradients, every 22.5 degrees, as literals (the same table
/// as [`crate::noise`]'s).
const GRADIENTS: [[f32; 2]; 16] = [
    [1.0, 0.0],
    [0.923_879_5, 0.382_683_43],
    [0.707_106_77, 0.707_106_77],
    [0.382_683_43, 0.923_879_5],
    [0.0, 1.0],
    [-0.382_683_43, 0.923_879_5],
    [-0.707_106_77, 0.707_106_77],
    [-0.923_879_5, 0.382_683_43],
    [-1.0, 0.0],
    [-0.923_879_5, -0.382_683_43],
    [-0.707_106_77, -0.707_106_77],
    [-0.382_683_43, -0.923_879_5],
    [0.0, -1.0],
    [0.382_683_43, -0.923_879_5],
    [0.707_106_77, -0.707_106_77],
    [0.923_879_5, -0.382_683_43],
];

/// Gradient noise on a `px` by `py` lattice over one tile, about `[-1, 1]`,
/// repeating once per tile. The gradients are taken in the stretched cell,
/// so a long cell gives a long feature.
fn gradient2(u: f32, v: f32, px: u32, py: u32, seed: u32) -> f32 {
    let wrap = |i: i64, p: u32| i.rem_euclid(i64::from(p)) as u32;
    let x = u * px as f32;
    let y = v * py as f32;
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i64, fy as i64);
    let (tx, ty) = (x - fx, y - fy);
    let corner = |dx: i64, dy: i64| {
        let h = mix(wrap(ix + dx, px) ^ mix(wrap(iy + dy, py) ^ mix(seed)));
        let g = GRADIENTS[(h & 15) as usize];
        g[0] * (tx - dx as f32) + g[1] * (ty - dy as f32)
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (sx, sy) = (fade(tx), fade(ty));
    let bottom = lerp(corner(0, 0), corner(1, 0), sx);
    let top = lerp(corner(0, 1), corner(1, 1), sx);
    lerp(bottom, top, sy) * std::f32::consts::SQRT_2
}

/// A point in `[0, 1)` from a hash, for the tests' sampling.
#[cfg(test)]
fn sample_point(i: u32) -> f32 {
    crate::noise::unit(mix(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes(json: &str) -> Shapes {
        let shapes: Shapes = serde_json::from_str(json).unwrap();
        shapes.check("test").unwrap();
        shapes
    }

    /// Shapes and streaks repeat once per tile, a shape over the edge
    /// included.
    #[test]
    fn shapes_and_streaks_repeat_once_per_tile() {
        let s = shapes(
            r#"{ "profile": "round", "width": 0.02, "shapes": [
                { "line": [-0.1, 0.5, 0.3, 0.9], "width": 0.05 },
                { "rect": [0.8, 0.8, 1.2, 1.1], "round": 0.03, "width": 0.02 },
                { "disc": [0.02, 0.5], "radius": [0.1, 0.06] },
                { "dots": [0.0, 0.03, 1.0, 0.03], "count": 9, "radius": [0.01, 0.01] } ] }"#,
        );
        let streaks = Streaks {
            scale: [3, 17],
            octaves: 3,
            gain: 0.5,
            warp: 0.05,
            warp_scale: 4,
            contrast: 1.0,
        };
        let mut hits = 0;
        for i in 0..400u32 {
            let u = sample_point(i) * 0.999;
            let v = sample_point(i + 7000) * 0.999;
            for (du, dv) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (1.0, -1.0)] {
                let (a, b) = (s.sample(u, v), s.sample(u + du, v + dv));
                assert!((a.0 - b.0).abs() < 2e-3, "{u} {v}: {a:?} {b:?}");
                let (a, b) = (streaks.sample(u, v, 5), streaks.sample(u + du, v + dv, 5));
                assert!((a - b).abs() < 2e-3);
            }
            hits += usize::from(s.sample(u, v).0 > 0.0);
        }
        assert!(hits > 10, "the shapes were sampled: {hits}");
    }

    /// A shape across the tile's edge appears on the opposite side.
    #[test]
    fn a_shape_over_the_edge_comes_back_on_the_other_side() {
        let s = shapes(r#"{ "shapes": [ { "disc": [0.0, 0.5], "radius": [0.1, 0.1] } ] }"#);
        assert_eq!(s.sample(0.05, 0.5).0, 1.0);
        assert_eq!(s.sample(0.95, 0.5).0, 1.0);
        assert_eq!(s.sample(0.5, 0.5).0, 0.0);
    }

    #[test]
    fn profiles_read_the_distance() {
        let at = |profile: &str, x: f32| {
            shapes(&format!(
                r#"{{ "profile": "{profile}", "width": 0.1, "soft": 0.0,
                     "shapes": [ {{ "rect": [0.2, 0.2, 0.8, 0.8] }} ] }}"#
            ))
            .sample(x, 0.5)
            .0
        };
        // 0.05 inside the edge, at x = 0.25; 0.3 inside at the centre.
        assert_eq!(at("flat", 0.25), 1.0);
        assert!((at("bevel", 0.25) - 0.5).abs() < 1e-4);
        assert!((at("round", 0.25) - 0.75f32.sqrt()).abs() < 1e-4);
        assert_eq!(at("round", 0.5), 1.0);
        assert!((at("edge", 0.2) - 1.0).abs() < 1e-4);
        assert!(at("edge", 0.5) < 1e-4);
        assert_eq!(at("flat", 0.1), 0.0);
    }

    #[test]
    fn lines_dots_and_outlines_measure_true() {
        let flat = |shape: &str| {
            let s = shapes(&format!(r#"{{ "soft": 0.0, "shapes": [ {shape} ] }}"#));
            move |x: f32, y: f32| s.sample(x, y).0
        };
        let line = flat(r#"{ "line": [0.2, 0.5, 0.8, 0.5], "width": 0.04 }"#);
        assert_eq!(line(0.5, 0.515), 1.0);
        assert_eq!(line(0.5, 0.525), 0.0);
        assert_eq!(line(0.815, 0.5), 1.0, "square ends reach half a width");
        let dots = flat(r#"{ "dots": [0.1, 0.5, 0.9, 0.5], "count": 5, "radius": [0.02, 0.02] }"#);
        assert_eq!(dots(0.3, 0.5), 1.0);
        assert_eq!(dots(0.4, 0.5), 0.0);
        let ring = flat(r#"{ "disc": [0.5, 0.5], "radius": [0.2, 0.2], "width": 0.02 }"#);
        assert_eq!(ring(0.7, 0.5), 1.0);
        assert_eq!(ring(0.5, 0.5), 0.0);
    }

    #[test]
    fn malformed_shapes_are_refused() {
        let refuse = |json: &str| {
            let shapes: Shapes = serde_json::from_str(json).unwrap();
            assert!(shapes.check("t").is_err(), "{json}");
        };
        refuse(r#"{ "shapes": [] }"#);
        refuse(r#"{ "shapes": [ { "line": [0, 0, 1, 1] } ] }"#);
        refuse(r#"{ "shapes": [ { "line": [0, 0, 1, 1], "rect": [0, 0, 1, 1], "width": 0.1 } ] }"#);
        refuse(r#"{ "shapes": [ { "disc": [0.5, 0.5] } ] }"#);
        refuse(r#"{ "shapes": [ { "dots": [0, 0, 1, 1], "radius": [0.1, 0.1] } ] }"#);
        refuse(r#"{ "shapes": [ { "rect": [0.5, 0, 0.1, 1] } ] }"#);
        refuse(r#"{ "profile": "round", "shapes": [ { "rect": [0, 0, 1, 1] } ] }"#);
        refuse(r#"{ "shapes": [ { "rect": [0, 0, 5, 1] } ] }"#);
    }

    /// Streaks are longer along the axis with fewer cells.
    #[test]
    fn streaks_run_along_their_long_axis() {
        let streaks = Streaks {
            scale: [32, 2],
            octaves: 1,
            gain: 0.5,
            warp: 0.0,
            warp_scale: 4,
            contrast: 1.0,
        };
        let (mut along, mut across) = (0.0, 0.0);
        for i in 0..2000u32 {
            let (u, v) = (sample_point(i), sample_point(i + 9000));
            let here = streaks.sample(u, v, 3);
            along += (streaks.sample(u, v + 0.01, 3) - here).abs();
            across += (streaks.sample(u + 0.01, v, 3) - here).abs();
        }
        assert!(across > 4.0 * along, "across {across} along {along}");
    }
}
