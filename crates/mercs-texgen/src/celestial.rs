//! **The space missions' celestial images remade** (wave 5, S11; the owner's
//! Q17 of stage 7: "redo the various other celestial textures that are present
//! for those missions as part of the enhancement suite as the current textures
//! for the distant planetary bodies and nebulas are looking quite dated. Keep
//! them for classic, replace them for enhanced."; ADR 0074).
//!
//! **What they are** (the census, `celestial_census` in mercs-app's archive
//! tests): Titanium's space dome `skydom1` (`TL1STARD`) holds seven panels
//! on spa1 and six on spa2 (spa3 has no dome; the 8-bit build has none at
//! all), each a 128-texel image with a graded alpha in sixteen levels, 20 to
//! 57 degrees across on the sky: `SPA1OBJ1` a galaxy among specks of stars,
//! `SPA1OBJ2` a blue planet, `SPA1OBJ3` a brown planet with a moon before it
//! and a small violet one in a violet haze, `SPA1OBJ4` four moons in a
//! nebula, `SPA1OBJ5` an asteroid field over a violet haze, `SPA1OBJ6` a
//! swirl of nebula, and `MCC1SUN` the white flare of a star.
//!
//! **What is made**: each image again over its face's own square (`s` along
//! the face's first edge, `t` along its last), sampled through the face's own
//! texel coordinates as the original is, so every body stands where it did,
//! at [`SIZE`] texels a side. A committed recipe per image (`celestial/`,
//! keyed by the original's pixel key) names what the image holds, measured
//! from its pixels (`docs/design/texture-families.md`, *The space missions'
//! celestial images*):
//!
//! - **Bodies** (planets and moons): an ellipse each (most are circles),
//!   drawn back to front as spheres. The surface keeps the original's colours
//!   and markings, its painted light taken out (divided by a broad blur of its
//!   own lightness), with a fine detail laid over at the new resolution; it is
//!   lit by the sun's direction in the image's axes (the space dome's own sun
//!   panel, so the sky's planets are lit from its star), a soft terminator and
//!   a faint fill on the night side. Where the recipe gives one, an
//!   atmosphere: a rim brightening toward the limb and a thin halo outside it,
//!   strongest toward the sun.
//! - **Gas** (every nebula, the haze behind the bodies): the original's
//!   colour and cover upscaled smoothly (the sixteen alpha bands made one
//!   gradient), with a domain-warped fractal structure laid over that keeps
//!   its mean cover, so it reads as soft, deep gas.
//! - **Rocks** (the asteroid field): the original's rocks, found by hue,
//!   their outlines kept sharp at the new resolution and lit again in part
//!   from their own shapes.
//! - **Specks** (the galaxy's scattered stars): each small isolated speck
//!   drawn as a crisp point of its colour.
//! - **A sun**: the flare made again from its measured profile, a hot core,
//!   a smooth corona and its rays, without the original's sixteen rings.
//!
//! **Deterministic**, as the rest of the crate: integer hashes, periodic
//! noise and the four arithmetic operations and `sqrt`; no platform
//! transcendental (the crate's test reads this file too). Made at a
//! mission's load and kept in the texture cache by [`digest`]; the recipes
//! are committed, the images never are.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::noise::{fbm, ridged, salt, saturate, smoothstep};
use crate::sky::{Image, by_rows, byte, cubic, threads};

/// The recipe format this module reads.
pub const CELESTIAL_FORMAT: u32 = 1;

/// The generator's version: raised by any change that moves a byte of any
/// image, which changes every [`digest`].
/// 2: a body may be drawn round on the sky (P12); 3: a round body is kept
/// on its face (P12, before it shipped); 4: raised with the client's default
/// that draws every body round (P12's follow-up), so no cache entry made
/// under the earlier default is taken for a planet; 5: a body's atmosphere
/// kept on its face with it (the blue planet).
pub const CELESTIAL_GENERATOR_VERSION: u32 = 5;

/// **The made images' side, in texels.** The panels stand 20 to 57 degrees
/// across on the sky; a headset shows about 17 to 20 pixels a degree at its
/// centre and a 1080p desktop view about 16, so 1,024 texels hold the
/// largest (57 degrees, `SPA1OBJ3`) at about one texel a pixel and the rest
/// at two or more.
pub const SIZE: u32 = 1024;

/// An atmosphere: its colour (sRGB), its halo's width as a share of the
/// body's radius, and its strength.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Atmosphere {
    pub colour: [u8; 3],
    pub width: f32,
    pub strength: f32,
}

/// A planet or a moon: an ellipse in the original's texels (centres at
/// `i + 0.5`), its first radius along `axis` (a unit vector in the image's
/// axes, `x` right and `y` down), its second across it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub name: String,
    pub centre: [f32; 2],
    pub radii: [f32; 2],
    #[serde(default = "default_axis")]
    pub axis: [f32; 2],
    /// The light on its sunlit face, in multiples of its colour (linear).
    #[serde(default = "default_light")]
    pub light: f32,
    /// The fine detail's strength, a share of its colour.
    #[serde(default = "default_detail")]
    pub detail: f32,
    /// The light on its night side, a share of its sunlit face's (the
    /// glow of what is about it).
    #[serde(default = "default_fill")]
    pub fill: f32,
    #[serde(default)]
    pub atmosphere: Option<Atmosphere>,
    /// **Drawn round on the sky** (wave 5, P12; the owner's Q16 of stage 9,
    /// the moons' shape: "Round."): its outline is the circle on the sky
    /// whose area is the painted ellipse's there, carried back into the
    /// image through its face ([`Face::corners`], [`Outline::drawn`]). The
    /// painted ellipse (`radii`, `axis`) still says which of the original's
    /// texels are the body's, and so its colour and the gas behind it; its
    /// centre is kept. Without the face's corners it is drawn as painted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
}

/// **A body's outline as drawn**: an ellipse in the original's texels, its
/// first radius along `axis` (a unit vector in the image's axes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub centre: [f32; 2],
    pub radii: [f32; 2],
    pub axis: [f32; 2],
}

impl Outline {
    /// The ellipse the recipe paints.
    #[must_use]
    pub fn painted(body: &Body) -> Self {
        Self {
            centre: body.centre,
            radii: body.radii,
            axis: body.axis,
        }
    }

    /// **The outline a body is drawn with** on `face` (an image of `width`
    /// by `height` texels): the painted ellipse, or, for a body drawn
    /// [`Body::round`] on a face with corners, the ellipse in the image that
    /// the sky shows as a circle with the painted ellipse's area on the sky,
    /// about the same centre.
    #[must_use]
    pub fn drawn(body: &Body, face: &Face, width: f32, height: f32) -> Self {
        let painted = Self::painted(body);
        if !body.round {
            return painted;
        }
        let Some(j) = sky_metric(face, body.centre, width, height) else {
            return painted;
        };
        // The image's metric on the sky, G = JᵀJ: a texel step's square.
        let g = [
            j[0][0] * j[0][0] + j[1][0] * j[1][0],
            j[0][0] * j[0][1] + j[1][0] * j[1][1],
            j[0][1] * j[0][1] + j[1][1] * j[1][1],
        ];
        let det = (j[0][0] * j[1][1] - j[0][1] * j[1][0]).abs();
        // The painted ellipse's area on the sky is π r² for this r.
        let r2 = f64::from(body.radii[0]) * f64::from(body.radii[1]) * det;
        // G's eigenvalues, the smaller first, and the smaller's eigenvector.
        let mean = (g[0] + g[2]) / 2.0;
        let half = (g[0] - g[2]) / 2.0;
        let spread = (half * half + g[1] * g[1]).sqrt();
        let (small, large) = (mean - spread, mean + spread);
        if det <= 0.0 || small <= 0.0 {
            return painted;
        }
        let (vx, vy) = if g[1].abs() > 1e-18 {
            (g[1], small - g[0])
        } else if g[0] <= g[2] {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        let l = (vx * vx + vy * vy).sqrt();
        let round = Self {
            centre: body.centre,
            radii: [(r2 / small).sqrt() as f32, (r2 / large).sqrt() as f32],
            axis: [(vx / l) as f32, (vy / l) as f32],
        };
        // Its atmosphere's halo reaches beyond the limb (`made`'s width).
        let halo = body
            .atmosphere
            .as_ref()
            .map_or(0.0, |air| air.width * round.radii[0].min(round.radii[1]));
        round.on_the_face(face, width, height, halo)
    }

    /// **Kept on its face**: the face shows only the part of the image its
    /// texels span, so an outline grown past that edge would be cut straight
    /// (`SPA1OBJ4`'s right moon, round, passed its face's right edge by
    /// 2.5 texels; the blue planet, painted, already cut its halo there). Its
    /// centre is moved in by the least that keeps the whole outline, its
    /// `halo` (texels beyond the limb) and a texel more inside; where the
    /// span is too narrow for all of it, the outline is centred in the span,
    /// so what is cut is cut evenly. Its size is kept.
    #[must_use]
    pub fn on_the_face(self, face: &Face, width: f32, height: f32, halo: f32) -> Self {
        let [ax, ay] = self.axis;
        let [ra, rb] = self.radii;
        // The ellipse's half extents along the image's axes, the halo and a
        // texel.
        let reach = [
            (ra * ra * ax * ax + rb * rb * ay * ay).sqrt() + halo + 1.0,
            (ra * ra * ay * ay + rb * rb * ax * ax).sqrt() + halo + 1.0,
        ];
        let mut centre = self.centre;
        for (k, size) in [width, height].into_iter().enumerate() {
            let low = face
                .texels
                .iter()
                .map(|t| t[k])
                .fold(f32::INFINITY, f32::min);
            let high = face
                .texels
                .iter()
                .map(|t| t[k])
                .fold(f32::NEG_INFINITY, f32::max);
            // The repeat of the image the centre lies in on the face.
            let Some(span) = (-1..=2).find_map(|r| {
                let at = centre[k] / size + r as f32;
                (low <= at && at <= high)
                    .then_some(((low - r as f32) * size, (high - r as f32) * size))
            }) else {
                continue;
            };
            if span.1 - span.0 > 2.0 * reach[k] {
                centre[k] = centre[k].clamp(span.0 + reach[k], span.1 - reach[k]);
            } else if centre[k] - reach[k] < span.0 || centre[k] + reach[k] > span.1 {
                centre[k] = (span.0 + span.1) / 2.0;
            }
        }
        Self { centre, ..self }
    }
}

/// **The sky's measure of the image at a point** `at` (original texels) on
/// `face`: the 2 by 2 map from a texel step there to radians on the sky as
/// the eye at the origin sees it (two orthonormal axes across the line of
/// sight), from the face's corners and texels. `None` without corners, or
/// where the face does not show the point.
#[must_use]
pub fn sky_metric(face: &Face, at: [f32; 2], width: f32, height: f32) -> Option<[[f64; 2]; 2]> {
    let corners = face.corners?;
    let c = corners.map(|p| p.map(f64::from));
    let t = face.texels.map(|p| p.map(f64::from));
    let (w, h) = (f64::from(width), f64::from(height));
    let lerp = |a: f64, b: f64, k: f64| a + (b - a) * k;
    let uv = |s: f64, q: f64| {
        [0, 1].map(|k| lerp(lerp(t[0][k], t[1][k], s), lerp(t[3][k], t[2][k], s), q))
    };
    // d(uv)/ds and d(uv)/dt of the bilinear map, as `made` lays it.
    let d_uv = |s: f64, q: f64| {
        let ds = [0, 1].map(|k| lerp(t[1][k] - t[0][k], t[2][k] - t[3][k], q));
        let dq = [0, 1].map(|k| lerp(t[3][k] - t[0][k], t[2][k] - t[1][k], s));
        (ds, dq)
    };
    // The face's (s, t) at the point: Newton's steps from the middle, over
    // the image's repeats the face may show; the one nearest the face.
    let mut best: Option<(f64, [f64; 2])> = None;
    for i in -1..=2 {
        for k in -1..=2 {
            let target = [
                f64::from(at[0]) / w + f64::from(i),
                f64::from(at[1]) / h + f64::from(k),
            ];
            let mut st = [0.5, 0.5];
            for _ in 0..24 {
                let p = uv(st[0], st[1]);
                let (ds, dq) = d_uv(st[0], st[1]);
                let det = ds[0] * dq[1] - dq[0] * ds[1];
                if det.abs() < 1e-12 {
                    break;
                }
                let (ex, ey) = (p[0] - target[0], p[1] - target[1]);
                st[0] -= (dq[1] * ex - dq[0] * ey) / det;
                st[1] -= (-ds[1] * ex + ds[0] * ey) / det;
            }
            let off = (st[0] - 0.5).abs().max((st[1] - 0.5).abs());
            if off.is_finite() && best.is_none_or(|(o, _)| off < o) {
                best = Some((off, st));
            }
        }
    }
    let (off, [s, q]) = best?;
    if off > 0.75 {
        return None;
    }
    let point = [0, 1, 2].map(|k| lerp(lerp(c[0][k], c[1][k], s), lerp(c[3][k], c[2][k], s), q));
    let dp_ds = [0, 1, 2].map(|k| lerp(c[1][k] - c[0][k], c[2][k] - c[3][k], q));
    let dp_dq = [0, 1, 2].map(|k| lerp(c[3][k] - c[0][k], c[2][k] - c[1][k], s));
    let (ds, dq) = d_uv(s, q);
    // d(px, py)/d(s, t), and its inverse d(s, t)/d(px, py).
    let (a, b, cc, d) = (ds[0] * w, dq[0] * w, ds[1] * h, dq[1] * h);
    let det = a * d - b * cc;
    if det.abs() < 1e-12 {
        return None;
    }
    let (s_x, q_x, s_y, q_y) = (d / det, -cc / det, -b / det, a / det);
    let along_x = [0, 1, 2].map(|k| dp_ds[k] * s_x + dp_dq[k] * q_x);
    let along_y = [0, 1, 2].map(|k| dp_ds[k] * s_y + dp_dq[k] * q_y);
    let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let r = dot(point, point).sqrt();
    if r <= 0.0 {
        return None;
    }
    let n = point.map(|v| v / r);
    let across = |v: [f64; 3]| {
        let along = dot(v, n);
        [0, 1, 2].map(|k| (v[k] - n[k] * along) / r)
    };
    let (x, y) = (across(along_x), across(along_y));
    let lx = dot(x, x).sqrt();
    if lx <= 0.0 {
        return None;
    }
    let e1 = x.map(|v| v / lx);
    let e2 = [
        n[1] * e1[2] - n[2] * e1[1],
        n[2] * e1[0] - n[0] * e1[2],
        n[0] * e1[1] - n[1] * e1[0],
    ];
    Some([[dot(e1, x), dot(e1, y)], [dot(e2, x), dot(e2, y)]])
}

fn default_axis() -> [f32; 2] {
    [1.0, 0.0]
}

fn default_light() -> f32 {
    1.6
}

fn default_detail() -> f32 {
    0.2
}

fn default_fill() -> f32 {
    0.04
}

/// The gas's terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Gas {
    /// How far its structure moves its cover, a share either way.
    pub structure: f32,
    /// How far its structure moves its colour's light.
    pub shade: f32,
    /// The structure's coarsest cells across the image.
    pub scale: u32,
    pub octaves: u32,
    /// How far the structure is warped, in images.
    pub warp: f32,
    /// How far the original's cover is softened first (0 to 1: one texel's
    /// blur), so its sixteen bands and its stepped outline go.
    pub soften: f32,
    /// The fine filaments' strength in its light.
    pub filaments: f32,
}

impl Default for Gas {
    fn default() -> Self {
        Self {
            structure: 0.35,
            shade: 0.25,
            scale: 5,
            octaves: 6,
            warp: 0.06,
            soften: 1.0,
            filaments: 0.3,
        }
    }
}

/// The asteroid field's rocks: the texels whose red stands `hue` over their
/// blue and whose cover is near whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rocks {
    pub hue: f32,
    /// How much of their light is made again from their shapes, 0 to 1.
    pub relight: f32,
    pub detail: f32,
}

/// The scattered specks: components of the cover no larger than `most`
/// texels, each drawn as a point `sigma` original texels wide, its light
/// `gain` times its colour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Specks {
    pub most: u32,
    pub sigma: f32,
    pub gain: f32,
}

/// A ray of a sun's flare, through its centre both ways: its direction (a
/// unit vector in the image's axes), its length and width in original
/// texels, and its cover at the core.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ray {
    pub direction: [f32; 2],
    pub length: f32,
    pub width: f32,
    pub strength: f32,
}

/// A sun: its centre, its core's radius, its cover by radius (original
/// texels, `0..=1`, read off the original's rings) and its rays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sun {
    pub centre: [f32; 2],
    pub core: f32,
    pub profile: Vec<[f32; 2]>,
    pub rays: Vec<Ray>,
}

/// **An image's recipe**, as its file holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CelestialRecipe {
    /// [`CELESTIAL_FORMAT`].
    pub format: u32,
    /// The image's name in the archive.
    pub name: String,
    /// Its pixel key (`crate::key`).
    pub key: String,
    /// What it is, in a sentence.
    pub material: String,
    pub seed: u32,
    /// Back to front.
    #[serde(default)]
    pub bodies: Vec<Body>,
    #[serde(default)]
    pub gas: Gas,
    #[serde(default)]
    pub rocks: Option<Rocks>,
    #[serde(default)]
    pub specks: Option<Specks>,
    #[serde(default)]
    pub sun: Option<Sun>,
}

/// Why a recipe was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CelestialRecipeError(pub String);

impl std::fmt::Display for CelestialRecipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CelestialRecipeError {}

impl CelestialRecipe {
    /// Parse and check a recipe.
    ///
    /// # Errors
    ///
    /// The text is not a recipe, or a term is out of its range.
    pub fn parse(text: &str) -> Result<Self, CelestialRecipeError> {
        let recipe: Self =
            serde_json::from_str(text).map_err(|error| CelestialRecipeError(error.to_string()))?;
        recipe.check()?;
        Ok(recipe)
    }

    /// The terms' ranges.
    ///
    /// # Errors
    ///
    /// The first term out of its range.
    pub fn check(&self) -> Result<(), CelestialRecipeError> {
        let refuse = |what: &str| Err(CelestialRecipeError(format!("{}: {what}", self.name)));
        if self.format != CELESTIAL_FORMAT {
            return refuse("an unknown format");
        }
        if self.key.len() != 64 || !self.key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return refuse("the key is not 64 hex digits");
        }
        let unit = |v: [f32; 2]| ((v[0] * v[0] + v[1] * v[1]) - 1.0).abs() < 1e-3;
        for body in &self.bodies {
            if !(body.radii[0] > 1.0 && body.radii[1] > 1.0 && unit(body.axis)) {
                return refuse("a body's radii or axis");
            }
        }
        if self.gas.scale == 0 || self.gas.octaves == 0 || self.gas.octaves > 10 {
            return refuse("the gas's lattice");
        }
        if let Some(sun) = &self.sun {
            if sun.profile.len() < 2 || sun.rays.iter().any(|r| !unit(r.direction)) {
                return refuse("the sun's profile or a ray's direction");
            }
        }
        Ok(())
    }
}

macro_rules! committed {
    ($($name:literal),* $(,)?) => {
        &[$((
            concat!($name, ".json"),
            include_str!(concat!("../celestial/", $name, ".json")),
        )),*]
    };
}

/// Every committed recipe: its file under `celestial/` and its text. A test
/// holds this list equal to the directory.
pub const RECIPES: &[(&str, &str)] = committed![
    "MCC1SUN", "SPA1OBJ1", "SPA1OBJ2", "SPA1OBJ3", "SPA1OBJ4", "SPA1OBJ5", "SPA1OBJ6",
];

/// The committed recipes, parsed.
///
/// # Panics
///
/// A committed recipe does not parse; a test holds that none does.
#[must_use]
pub fn recipes() -> Vec<CelestialRecipe> {
    RECIPES
        .iter()
        .map(|(name, text)| {
            CelestialRecipe::parse(text).unwrap_or_else(|error| panic!("celestial/{name}: {error}"))
        })
        .collect()
}

/// The committed recipe for an image's pixel key, or `None`.
#[must_use]
pub fn recipe_for(key: &str) -> Option<CelestialRecipe> {
    recipes()
        .into_iter()
        .find(|recipe| recipe.key.eq_ignore_ascii_case(key))
}

/// **How a face shows its image**: each corner's place in the image (in
/// image repeats, as the original normalises them; corner 0 at `s = t = 0`,
/// 1 at `s = 1`, 3 at `t = 1`), and the sun's direction in the image's own
/// axes at the face (`x` right, `y` down the rows, `z` toward the eye), a
/// unit vector; `[0, 0, 1]` lights it from the eye, as painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub texels: [[f32; 2]; 4],
    pub light: [f32; 3],
    /// The face's corners about the eye, in the texels' order (P12): what
    /// a body drawn [`Body::round`] is measured on the sky by. `None` draws
    /// every body as painted.
    pub corners: Option<[[f32; 3]; 4]>,
}

/// **The cache's name for a made image**: the generator's version, the
/// recipe, the face, the size and the original's bytes, hashed.
#[must_use]
pub fn digest(recipe: &CelestialRecipe, face: &Face, size: u32, original: &Image) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"openmercs-celestial");
    hash.update(CELESTIAL_GENERATOR_VERSION.to_le_bytes());
    hash.update(serde_json::to_string(recipe).unwrap_or_default().as_bytes());
    for t in face.texels {
        hash.update(t[0].to_le_bytes());
        hash.update(t[1].to_le_bytes());
    }
    for l in face.light {
        hash.update(l.to_le_bytes());
    }
    if let Some(corners) = face.corners {
        for v in corners.iter().flatten() {
            hash.update(v.to_le_bytes());
        }
    }
    hash.update(size.to_le_bytes());
    hash.update(original.width.to_le_bytes());
    hash.update(original.height.to_le_bytes());
    hash.update(&original.rgba);
    hash.finalize().into()
}

/// A grid of `channels` floats a texel.
struct Grid {
    width: usize,
    height: usize,
    channels: usize,
    values: Vec<f32>,
}

impl Grid {
    fn new(width: usize, height: usize, channels: usize) -> Self {
        Self {
            width,
            height,
            channels,
            values: vec![0.0; width * height * channels],
        }
    }

    fn at(&self, x: usize, y: usize) -> &[f32] {
        let i = (y * self.width + x) * self.channels;
        &self.values[i..i + self.channels]
    }

    fn at_mut(&mut self, x: usize, y: usize) -> &mut [f32] {
        let i = (y * self.width + x) * self.channels;
        &mut self.values[i..i + self.channels]
    }

    /// A Catmull-Rom sample at a point in texels, wrapping both ways.
    fn sample(&self, x: f32, y: f32, out: &mut [f32]) {
        cubic(&self.values, self.width, self.height, x, y, true, out);
    }

    /// Fill every texel `known` does not mark from its known neighbours,
    /// ring by ring outward (wrapping), then soften what was filled.
    fn fill(&mut self, known: &[bool]) {
        let (w, h, c) = (self.width, self.height, self.channels);
        let mut known = known.to_vec();
        let filled: Vec<bool> = known.iter().map(|k| !k).collect();
        if known.iter().all(|k| !k) {
            return;
        }
        loop {
            let mut next = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    if known[y * w + x] {
                        continue;
                    }
                    let mut sum = vec![0.0f32; c];
                    let mut n = 0.0;
                    for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                        let xx = (x as i64 + dx).rem_euclid(w as i64) as usize;
                        let yy = (y as i64 + dy).rem_euclid(h as i64) as usize;
                        if known[yy * w + xx] {
                            for (s, v) in sum.iter_mut().zip(self.at(xx, yy)) {
                                *s += v;
                            }
                            n += 1.0;
                        }
                    }
                    if n > 0.0 {
                        next.push((x, y, sum.into_iter().map(|s| s / n).collect::<Vec<_>>()));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            for (x, y, value) in next {
                self.at_mut(x, y).copy_from_slice(&value);
                known[y * w + x] = true;
            }
        }
        for _ in 0..4 {
            let before = self.values.clone();
            for y in 0..h {
                for x in 0..w {
                    if !filled[y * w + x] {
                        continue;
                    }
                    for k in 0..c {
                        let mut sum = 0.0;
                        for (dx, dy) in [(0i64, 0i64), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let xx = (x as i64 + dx).rem_euclid(w as i64) as usize;
                            let yy = (y as i64 + dy).rem_euclid(h as i64) as usize;
                            sum += before[(yy * w + xx) * c + k];
                        }
                        self.values[(y * w + x) * c + k] = sum / 5.0;
                    }
                }
            }
        }
    }

    /// Three box blurs of `radius` texels each way (about a Gaussian),
    /// wrapping.
    fn blurred(&self, radius: usize) -> Self {
        let mut out = Self {
            width: self.width,
            height: self.height,
            channels: self.channels,
            values: self.values.clone(),
        };
        if radius == 0 {
            return out;
        }
        let (w, h, c) = (self.width as i64, self.height as i64, self.channels);
        let r = radius as i64;
        let n = (2 * r + 1) as f32;
        for _ in 0..3 {
            for horizontal in [true, false] {
                let before = out.values.clone();
                for y in 0..h {
                    for x in 0..w {
                        for k in 0..c {
                            let mut sum = 0.0;
                            for d in -r..=r {
                                let (xx, yy) = if horizontal {
                                    ((x + d).rem_euclid(w), y)
                                } else {
                                    (x, (y + d).rem_euclid(h))
                                };
                                sum += before[((yy * w + xx) as usize) * c + k];
                            }
                            out.values[((y * w + x) as usize) * c + k] = sum / n;
                        }
                    }
                }
            }
        }
        out
    }
}

/// An sRGB-coded value to light, and back: squared and its root, close to
/// the curve and exact everywhere.
fn to_light(c: f32) -> f32 {
    c * c
}

fn to_code(l: f32) -> f32 {
    l.max(0.0).sqrt()
}

fn lightness(rgb: &[f32]) -> f32 {
    0.2126 * to_light(rgb[0]) + 0.7152 * to_light(rgb[1]) + 0.0722 * to_light(rgb[2])
}

/// An offset wrapped to the nearer way round a period.
fn nearer(d: f32, period: f32) -> f32 {
    let mut d = d % period;
    if d > period / 2.0 {
        d -= period;
    } else if d < -period / 2.0 {
        d += period;
    }
    d
}

/// A body's place: its ellipse's coordinates at a point, `(qa, qb)`, in
/// radii along its axis and across it.
fn ellipse(body: &Body, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    outline_at(&Outline::painted(body), x, y, w, h)
}

/// [`ellipse`] for an outline as drawn.
fn outline_at(outline: &Outline, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    let dx = nearer(x - outline.centre[0], w);
    let dy = nearer(y - outline.centre[1], h);
    let [ax, ay] = outline.axis;
    let along = dx * ax + dy * ay;
    let across = -dx * ay + dy * ax;
    (along / outline.radii[0], across / outline.radii[1])
}

/// What the original holds, read once for a recipe.
struct Prepared {
    width: f32,
    height: f32,
    /// The gas: premultiplied colour and cover, the bodies, rocks and specks
    /// filled from about them.
    gas: Grid,
    /// Each body's colour, filled outward from what of it shows.
    bodies: Vec<(Grid, Grid, f32)>,
    /// The rocks' colour (filled) and their cover, and its blur (their
    /// shape).
    rocks: Option<(Grid, Grid, Grid)>,
    /// The specks: centre, colour (coded), cover.
    specks: Vec<([f32; 2], [f32; 3], f32)>,
}

fn prepare(recipe: &CelestialRecipe, original: &Image) -> Prepared {
    let (w, h) = (original.width as usize, original.height as usize);
    let (wf, hf) = (w as f32, h as f32);
    let texel = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        let p = &original.rgba[i..i + 4];
        [
            f32::from(p[0]) / 255.0,
            f32::from(p[1]) / 255.0,
            f32::from(p[2]) / 255.0,
            f32::from(p[3]) / 255.0,
        ]
    };
    let centre = |i: usize| i as f32 + 0.5;
    // Which body (front-most) covers each texel, and how far inside.
    let mut front: Vec<Option<(usize, f32)>> = vec![None; w * h];
    for y in 0..h {
        for x in 0..w {
            for (b, body) in recipe.bodies.iter().enumerate() {
                let (qa, qb) = ellipse(body, centre(x), centre(y), wf, hf);
                let r = (qa * qa + qb * qb).sqrt();
                let inset = (1.0 - r) * body.radii[0].min(body.radii[1]);
                if inset > -1.5 {
                    front[y * w + x] = Some((b, inset));
                }
            }
        }
    }
    // The rocks.
    let rockness = |p: [f32; 4]| -> f32 {
        recipe.rocks.as_ref().map_or(0.0, |rocks| {
            if p[3] < 0.8 {
                0.0
            } else {
                saturate((p[0] - p[2] - rocks.hue / 255.0) * 255.0 / 20.0)
            }
        })
    };
    // The specks: small components of the cover.
    let mut specks = Vec::new();
    let mut speck_texels = vec![false; w * h];
    if let Some(rule) = &recipe.specks {
        let mut label = vec![0usize; w * h];
        let mut next = 0;
        for start in 0..w * h {
            if label[start] != 0 || texel(start % w, start / w)[3] <= 0.02 {
                continue;
            }
            next += 1;
            let mut members = vec![start];
            label[start] = next;
            let mut i = 0;
            while i < members.len() && members.len() <= rule.most as usize {
                let (x, y) = (members[i] % w, members[i] / w);
                for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                        continue;
                    }
                    let j = yy as usize * w + xx as usize;
                    if label[j] == 0 && texel(xx as usize, yy as usize)[3] > 0.02 {
                        label[j] = next;
                        members.push(j);
                    }
                }
                i += 1;
            }
            if members.len() > rule.most as usize {
                continue;
            }
            let (mut sx, mut sy, mut sa) = (0.0, 0.0, 0.0);
            let mut best = [0.0f32; 4];
            for &m in &members {
                let p = texel(m % w, m / w);
                sx += centre(m % w) * p[3];
                sy += centre(m / w) * p[3];
                sa += p[3];
                if p[3] >= best[3] {
                    best = p;
                }
                speck_texels[m] = true;
            }
            if sa > 0.0 {
                specks.push(([sx / sa, sy / sa], [best[0], best[1], best[2]], best[3]));
            }
        }
    }
    // The gas: what is neither a body, a rock nor a speck.
    let mut gas = Grid::new(w, h, 4);
    let mut known = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = texel(x, y);
            let i = y * w + x;
            known[i] = front[i].is_none() && rockness(p) < 0.25 && !speck_texels[i];
            if known[i] {
                gas.at_mut(x, y)
                    .copy_from_slice(&[p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]);
            }
        }
    }
    gas.fill(&known);
    // A sun's image is all sun.
    if recipe.sun.is_some() {
        gas.values.iter_mut().for_each(|v| *v = 0.0);
    }
    if recipe.gas.soften > 0.0 {
        let soft = gas.blurred(1);
        let k = recipe.gas.soften.min(1.0);
        for (v, s) in gas.values.iter_mut().zip(&soft.values) {
            *v += (s - *v) * k;
        }
    }
    // Each body's colour from what of it shows (not under a body before it,
    // a texel in from its edge), and its broad lightness.
    let mut bodies = Vec::new();
    for (b, body) in recipe.bodies.iter().enumerate() {
        let mut colour = Grid::new(w, h, 3);
        let mut known = vec![false; w * h];
        let mut sum = 0.0;
        let mut n = 0.0;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (qa, qb) = ellipse(body, centre(x), centre(y), wf, hf);
                let inset = (1.0 - (qa * qa + qb * qb).sqrt()) * body.radii[0].min(body.radii[1]);
                let shows = front[i].is_some_and(|(f, _)| f == b) && inset > 1.0;
                if shows {
                    let p = texel(x, y);
                    colour.at_mut(x, y).copy_from_slice(&p[..3]);
                    known[i] = true;
                    sum += lightness(&p[..3]);
                    n += 1.0;
                }
            }
        }
        colour.fill(&known);
        let mut light = Grid::new(w, h, 1);
        for y in 0..h {
            for x in 0..w {
                let l = lightness(colour.at(x, y));
                light.at_mut(x, y)[0] = l;
            }
        }
        let radius = (body.radii[0].min(body.radii[1]) * 0.3 / 1.7).max(1.0) as usize;
        let mean = if n > 0.0 { sum / n } else { 0.0 };
        bodies.push((colour, light.blurred(radius), mean));
    }
    // The rocks.
    let rocks = recipe.rocks.as_ref().map(|_| {
        let mut colour = Grid::new(w, h, 3);
        let mut cover = Grid::new(w, h, 1);
        let mut known = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let p = texel(x, y);
                let r = rockness(p);
                cover.at_mut(x, y)[0] = r;
                if r > 0.5 {
                    colour.at_mut(x, y).copy_from_slice(&p[..3]);
                    known[y * w + x] = true;
                }
            }
        }
        colour.fill(&known);
        let shape = cover.blurred(1);
        // The outline's texel steps rounded off, its place kept.
        for (v, s) in cover.values.iter_mut().zip(&shape.values) {
            *v = (*v + *s) / 2.0;
        }
        let shape = shape.blurred(1);
        (colour, cover, shape)
    });
    Prepared {
        width: wf,
        height: hf,
        gas,
        bodies,
        rocks,
        specks,
    }
}

/// Lay `rgb` (coded) at cover `a` over `under` (coded colour, cover).
fn over(under: ([f32; 3], f32), rgb: [f32; 3], a: f32) -> ([f32; 3], f32) {
    let (c, cover) = under;
    let out = cover + a * (1.0 - cover);
    if out <= 0.0 {
        return (rgb, 0.0);
    }
    let mut mixed = [0.0; 3];
    for k in 0..3 {
        // Premultiplied in light, then coded again.
        let l = to_light(rgb[k]) * a + to_light(c[k]) * cover * (1.0 - a);
        mixed[k] = to_code(l / out);
    }
    (mixed, out)
}

/// A Catmull-Rom curve through `knots` (`[x, y]`, `x` rising), held flat
/// past its ends.
fn curve(knots: &[[f32; 2]], x: f32) -> f32 {
    if x <= knots[0][0] {
        return knots[0][1];
    }
    let last = knots.len() - 1;
    if x >= knots[last][0] {
        return knots[last][1];
    }
    let i = knots
        .iter()
        .rposition(|k| k[0] <= x)
        .unwrap_or(0)
        .min(last - 1);
    let (x0, x1) = (knots[i][0], knots[i + 1][0]);
    let t = (x - x0) / (x1 - x0);
    let p0 = knots[i.saturating_sub(1)][1];
    let p1 = knots[i][1];
    let p2 = knots[i + 1][1];
    let p3 = knots[(i + 2).min(last)][1];
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// **The image a face shows**, made again at `size` texels a side over the
/// face's own square. See the module's head.
#[must_use]
pub fn made(recipe: &CelestialRecipe, original: &Image, face: &Face, size: u32) -> Image {
    let prepared = prepare(recipe, original);
    let p = &prepared;
    let (wf, hf) = (p.width, p.height);
    let n = size.max(1);
    // Original texels a made texel: the face's spread over the image.
    let span = |a: [f32; 2], b: [f32; 2]| {
        let (du, dv) = ((b[0] - a[0]) * wf, (b[1] - a[1]) * hf);
        (du * du + dv * dv).sqrt()
    };
    let per = (span(face.texels[0], face.texels[1]) + span(face.texels[0], face.texels[3]))
        / 2.0
        / n as f32;
    let per = per.max(1e-4);
    let light = {
        let [x, y, z] = face.light;
        let l = (x * x + y * y + z * z).sqrt().max(1e-6);
        [x / l, y / l, z / l]
    };
    let seed = recipe.seed;
    // Each body's outline as drawn: painted, or round on the sky (P12).
    let outlines: Vec<Outline> = recipe
        .bodies
        .iter()
        .map(|body| Outline::drawn(body, face, wf, hf))
        .collect();
    by_rows(n, n, threads(), |row, out| {
        let t = (row as f32 + 0.5) / n as f32;
        let mut sample = [0.0f32; 4];
        let mut s3 = [0.0f32; 3];
        let mut s1 = [0.0f32; 1];
        for (column, texel) in out.chunks_exact_mut(4).enumerate() {
            let s = (column as f32 + 0.5) / n as f32;
            let lerp2 = |a: [f32; 2], b: [f32; 2], k: f32| {
                [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
            };
            let uv = lerp2(
                lerp2(face.texels[0], face.texels[1], s),
                lerp2(face.texels[3], face.texels[2], s),
                t,
            );
            let x = (uv[0] * wf).rem_euclid(wf);
            let y = (uv[1] * hf).rem_euclid(hf);
            let (iu, iv) = (x / wf, y / hf);
            // The gas, its structure laid over.
            p.gas.sample(x, y, &mut sample);
            let mut cover = saturate(sample[3]);
            let mut colour = if sample[3] > 0.002 {
                [
                    saturate(sample[0] / sample[3]),
                    saturate(sample[1] / sample[3]),
                    saturate(sample[2] / sample[3]),
                ]
            } else {
                [0.0; 3]
            };
            let g = &recipe.gas;
            let wu = iu + g.warp * fbm(iu, iv, g.scale, 3, 0.5, salt(seed, 11));
            let wv = iv + g.warp * fbm(iu, iv, g.scale, 3, 0.5, salt(seed, 12));
            let structure = fbm(wu, wv, g.scale, g.octaves, 0.55, salt(seed, 13));
            let shade = fbm(wu, wv, g.scale * 2, g.octaves, 0.5, salt(seed, 14))
                + g.filaments * (ridged(wu, wv, g.scale * 4, 4, 0.5, salt(seed, 15)) - 0.5);
            cover = saturate(cover * (1.0 + g.structure * structure));
            for c in &mut colour {
                *c = to_code(to_light(*c) * (1.0 + g.shade * shade).max(0.0));
            }
            let mut layer = (colour, cover);
            // The specks.
            if let Some(rule) = &recipe.specks {
                let sigma = rule.sigma.max(per * 0.8);
                for (at, rgb, a) in &p.specks {
                    let dx = nearer(x - at[0], wf);
                    let dy = nearer(y - at[1], hf);
                    let d2 = (dx * dx + dy * dy) / (sigma * sigma);
                    if d2 < 9.0 {
                        let fall = saturate(1.0 - d2 / 9.0);
                        let k = fall * fall * fall * fall;
                        let lit = rgb.map(|c| to_code(to_light(c) * rule.gain));
                        layer = over(layer, lit, saturate(a * k));
                    }
                }
            }
            // The rocks.
            if let (Some(rule), Some((rock_colour, rock_cover, rock_shape))) =
                (&recipe.rocks, &p.rocks)
            {
                rock_cover.sample(x, y, &mut s1);
                let edge = (per * 0.6).max(0.02);
                let a = smoothstep(0.5 - edge, 0.5 + edge, s1[0]);
                if a > 0.0 {
                    rock_colour.sample(x, y, &mut s3);
                    let mut h = [0.0f32; 1];
                    let mut hx = [0.0f32; 1];
                    let mut hy = [0.0f32; 1];
                    rock_shape.sample(x, y, &mut h);
                    rock_shape.sample(x + 0.5, y, &mut hx);
                    rock_shape.sample(x, y + 0.5, &mut hy);
                    let (gx, gy) = ((hx[0] - h[0]) * 4.0, (hy[0] - h[0]) * 4.0);
                    let len = (gx * gx + gy * gy + 1.0).sqrt();
                    let normal = [-gx / len, -gy / len, 1.0 / len];
                    let lambert = saturate(
                        normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2],
                    );
                    let relit = 0.25 + 1.2 * lambert;
                    let detail = 1.0 + rule.detail * fbm(iu, iv, 64, 3, 0.5, salt(seed, 21));
                    let k = (1.0 - rule.relight) + rule.relight * relit;
                    let rgb =
                        [s3[0], s3[1], s3[2]].map(|c| to_code(to_light(saturate(c)) * k * detail));
                    layer = over(layer, rgb, a);
                }
            }
            // The bodies, back to front.
            for (b, (body, outline)) in recipe.bodies.iter().zip(&outlines).enumerate() {
                let (qa, qb) = outline_at(outline, x, y, wf, hf);
                let r2 = qa * qa + qb * qb;
                let r = r2.sqrt();
                let least = outline.radii[0].min(outline.radii[1]);
                let [ax, ay] = outline.axis;
                // The point's way out from the centre in the image's axes.
                let out_x = qa * ax - qb * ay;
                let out_y = qa * ay + qb * ax;
                if let Some(air) = &body.atmosphere {
                    let beyond = (r - 1.0) * least;
                    let width = (air.width * least).max(per);
                    if beyond > -per && beyond < width {
                        let fade = saturate(1.0 - beyond.max(0.0) / width);
                        let toward = if r > 0.0 {
                            (out_x * light[0] + out_y * light[1]) / r
                        } else {
                            0.0
                        };
                        let lit = saturate(0.35 + 0.8 * toward) + saturate(-light[2]) * 0.6;
                        let a = saturate(air.strength * fade * fade * lit);
                        let rgb = air.colour.map(|c| f32::from(c) / 255.0);
                        layer = over(layer, rgb, a);
                    }
                }
                let inset = (1.0 - r) * least / per;
                let a = saturate(inset + 0.5);
                if a <= 0.0 {
                    continue;
                }
                let nz = (1.0 - r2.min(1.0)).sqrt();
                let normal = [out_x, out_y, nz];
                let (colour_grid, light_grid, mean) = &p.bodies[b];
                colour_grid.sample(x, y, &mut s3);
                light_grid.sample(x, y, &mut s1);
                // The painted light taken out, the mean kept.
                let flat = if s1[0] > 1e-5 {
                    (mean / s1[0]).clamp(0.4, 2.5)
                } else {
                    1.0
                };
                // Detail on the sphere, its coordinates the surface's.
                let sx = out_x / (1.0 + nz) * 0.45 + 0.5;
                let sy = out_y / (1.0 + nz) * 0.45 + 0.5;
                let detail = 1.0 + body.detail * fbm(sx, sy, 6, 6, 0.55, salt(seed, 31 + b as u32));
                let lambert = saturate(
                    (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2] + 0.06)
                        / 1.06,
                );
                let night = body.fill * body.light;
                let lit = night + (body.light - night) * lambert;
                let mut rgb =
                    [s3[0], s3[1], s3[2]].map(|c| to_light(saturate(c)) * flat * detail * lit);
                if let Some(air) = &body.atmosphere {
                    let limb = 1.0 - nz;
                    let rim = limb * limb * limb * air.strength;
                    let toward = saturate(
                        normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2] + 0.25,
                    );
                    for (k, c) in rgb.iter_mut().enumerate() {
                        let a = to_light(f32::from(air.colour[k]) / 255.0);
                        *c = *c * (1.0 - rim * toward * 0.6) + a * rim * toward * body.light;
                    }
                }
                layer = over(layer, rgb.map(to_code), a);
            }
            // The sun.
            if let Some(sun) = &recipe.sun {
                let dx = nearer(x - sun.centre[0], wf);
                let dy = nearer(y - sun.centre[1], hf);
                let r = (dx * dx + dy * dy).sqrt();
                let mut a = saturate(curve(&sun.profile, r));
                for ray in &sun.rays {
                    let along = (dx * ray.direction[0] + dy * ray.direction[1]).abs();
                    let across = (-dx * ray.direction[1] + dy * ray.direction[0]).abs();
                    let reach = saturate(1.0 - along / ray.length);
                    let width = (ray.width * (0.3 + 0.7 * reach)).max(per * 0.7);
                    let side = saturate(1.0 - across / width);
                    let v = ray.strength * reach * reach * side * side;
                    a = 1.0 - (1.0 - a) * (1.0 - saturate(v));
                }
                let core = smoothstep(sun.core + per, (sun.core - per).max(0.0), r);
                a = 1.0 - (1.0 - a) * (1.0 - core);
                layer = over(layer, [1.0, 1.0, 1.0], a);
            }
            let (rgb, a) = layer;
            texel[0] = byte(rgb[0]);
            texel[1] = byte(rgb[1]);
            texel[2] = byte(rgb[2]);
            texel[3] = byte(a);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every committed recipe parses and is listed**, and the list is the
    /// directory.
    #[test]
    fn the_recipes_are_the_directory() {
        let parsed = recipes();
        assert_eq!(parsed.len(), RECIPES.len());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("celestial");
        let mut files: Vec<String> = std::fs::read_dir(&dir)
            .expect("the recipes' directory")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".json"))
            .collect();
        files.sort();
        let mut listed: Vec<String> = RECIPES.iter().map(|(n, _)| (*n).to_owned()).collect();
        listed.sort();
        assert_eq!(files, listed);
        for recipe in &parsed {
            assert_eq!(
                recipe_for(&recipe.key).map(|r| r.name),
                Some(recipe.name.clone())
            );
        }
    }

    /// A 32-texel test image: a grey disc of radius 10 at the centre over a
    /// violet haze.
    fn disc_image() -> Image {
        let mut image = Image::clear(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let (dx, dy) = (x as f32 + 0.5 - 16.0, y as f32 + 0.5 - 16.0);
                let i = (y * 32 + x) * 4;
                if dx * dx + dy * dy < 100.0 {
                    image.rgba[i..i + 4].copy_from_slice(&[150, 150, 150, 255]);
                } else {
                    image.rgba[i..i + 4].copy_from_slice(&[80, 40, 90, 96]);
                }
            }
        }
        image
    }

    fn disc_recipe() -> CelestialRecipe {
        CelestialRecipe {
            format: CELESTIAL_FORMAT,
            name: "TEST".to_owned(),
            key: "0".repeat(64),
            material: String::new(),
            seed: 7,
            bodies: vec![Body {
                name: "disc".to_owned(),
                centre: [16.0, 16.0],
                radii: [10.0, 10.0],
                axis: [1.0, 0.0],
                light: 1.6,
                detail: 0.0,
                fill: 0.04,
                atmosphere: None,
                round: false,
            }],
            gas: Gas::default(),
            rocks: None,
            specks: None,
            sun: None,
        }
    }

    const WHOLE: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    fn at(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * image.width + x) * 4) as usize;
        [
            image.rgba[i],
            image.rgba[i + 1],
            image.rgba[i + 2],
            image.rgba[i + 3],
        ]
    }

    /// **A body drawn round is round on the sky, its area kept** (P12): on
    /// a face square to the eye whose image rows are squeezed to 0.7 of its
    /// columns, a painted circle of 20 texels is drawn 23.9 across and 16.7
    /// down, which the sky shows as a circle of the painted one's area; a
    /// body not drawn round, or a face without corners, keeps its paint.
    #[test]
    fn a_body_drawn_round_is_round_on_the_sky() {
        let face = Face {
            texels: [[0.0, 0.0], [1.0, 0.0], [1.0, 0.7], [0.0, 0.7]],
            light: [0.0, 0.0, 1.0],
            corners: Some([
                [-5.0, 5.0, -1000.0],
                [5.0, 5.0, -1000.0],
                [5.0, -5.0, -1000.0],
                [-5.0, -5.0, -1000.0],
            ]),
        };
        let mut body = disc_recipe().bodies[0].clone();
        body.centre = [64.0, 44.8];
        body.radii = [20.0, 20.0];
        assert_eq!(
            Outline::drawn(&body, &face, 128.0, 128.0),
            Outline::painted(&body)
        );
        body.round = true;
        let drawn = Outline::drawn(&body, &face, 128.0, 128.0);
        let (wide, narrow) = (
            drawn.radii[0].max(drawn.radii[1]),
            drawn.radii[0].min(drawn.radii[1]),
        );
        assert!(
            (wide - 20.0 * (128.0f32 / 89.6).sqrt()).abs() < 0.05,
            "{drawn:?}"
        );
        assert!(
            (narrow - 20.0 * (89.6f32 / 128.0).sqrt()).abs() < 0.05,
            "{drawn:?}"
        );
        // The wide radius lies along x, where a texel is the smaller step.
        let along_x = if drawn.radii[0] > drawn.radii[1] {
            drawn.axis[0].abs()
        } else {
            drawn.axis[1].abs()
        };
        assert!(along_x > 0.999, "{drawn:?}");
        // On the sky: the same radius both ways, and the painted area.
        let j = sky_metric(&face, body.centre, 128.0, 128.0).expect("shown");
        let on_sky = |v: [f32; 2]| {
            let (x, y) = (f64::from(v[0]), f64::from(v[1]));
            let s = [j[0][0] * x + j[0][1] * y, j[1][0] * x + j[1][1] * y];
            (s[0] * s[0] + s[1] * s[1]).sqrt()
        };
        let [ax, ay] = drawn.axis;
        let a = on_sky([ax * drawn.radii[0], ay * drawn.radii[0]]);
        let b = on_sky([-ay * drawn.radii[1], ax * drawn.radii[1]]);
        assert!((a / b - 1.0).abs() < 1e-3, "{a} {b}");
        let painted = on_sky([20.0, 0.0]) * on_sky([0.0, 20.0]);
        assert!((a * b / painted - 1.0).abs() < 1e-3, "{a} {b} {painted}");
        // Near the face's edge it moves in by the least that keeps it whole.
        let mut edge = body.clone();
        edge.centre = [118.0, 44.8];
        let moved = Outline::drawn(&edge, &face, 128.0, 128.0);
        assert!(
            (moved.centre[0] - (128.0 - wide - 1.0)).abs() < 0.1,
            "{moved:?}"
        );
        assert_eq!(moved.centre[1], 44.8);
        assert!(
            (moved.radii[0] - drawn.radii[0]).abs() < 0.2,
            "{moved:?} {drawn:?}"
        );
        // With a halo the span cannot hold, it is centred in the span.
        let off_centre = Outline {
            centre: [100.0, 44.8],
            ..drawn
        };
        let centred = off_centre.on_the_face(&face, 128.0, 128.0, 50.0);
        assert_eq!(centred.centre, [64.0, 44.8]);
        let bare = Face {
            corners: None,
            ..face
        };
        assert_eq!(
            Outline::drawn(&body, &bare, 128.0, 128.0),
            Outline::painted(&body)
        );
    }

    /// **A body is lit from the sun's side**: lit from the right (+x), its
    /// right limb is bright and its left dark; lit from the eye, both alike;
    /// it is opaque inside and the haze keeps its cover outside.
    #[test]
    fn a_body_is_lit_from_the_sun() {
        let image = disc_image();
        let recipe = disc_recipe();
        let right = made(
            &recipe,
            &image,
            &Face {
                texels: WHOLE,
                light: [1.0, 0.0, 0.0],
                corners: None,
            },
            128,
        );
        let eye = made(
            &recipe,
            &image,
            &Face {
                texels: WHOLE,
                light: [0.0, 0.0, 1.0],
                corners: None,
            },
            128,
        );
        let (east, west) = (at(&right, 64 + 30, 64), at(&right, 64 - 30, 64));
        assert!(east[0] > 150 && west[0] < 60, "{east:?} {west:?}");
        let (e, w) = (at(&eye, 64 + 30, 64), at(&eye, 64 - 30, 64));
        assert!(e[0].abs_diff(w[0]) <= 3, "{e:?} {w:?}");
        assert_eq!(east[3], 255);
        let haze = at(&right, 4, 4)[3];
        assert!((40..160).contains(&haze), "the haze's cover {haze}");
    }

    /// **The same recipe, face and size give the same bytes**, and a face
    /// mirrored left to right mirrors the image.
    #[test]
    fn the_made_image_is_deterministic_and_follows_the_face() {
        // A haze with a small body left of centre.
        let mut image = Image::clear(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let (dx, dy) = (x as f32 + 0.5 - 9.0, y as f32 + 0.5 - 16.0);
                let i = (y * 32 + x) * 4;
                let texel = if dx * dx + dy * dy < 36.0 {
                    [150, 150, 150, 255]
                } else {
                    [80, 40, 90, 96]
                };
                image.rgba[i..i + 4].copy_from_slice(&texel);
            }
        }
        let mut recipe = disc_recipe();
        recipe.bodies[0].centre = [9.0, 16.0];
        recipe.bodies[0].radii = [6.0, 6.0];
        let face = Face {
            texels: WHOLE,
            light: [0.0, 0.0, 1.0],
            corners: None,
        };
        let a = made(&recipe, &image, &face, 64);
        let b = made(&recipe, &image, &face, 64);
        assert_eq!(a.rgba, b.rgba);
        let mirrored = Face {
            texels: [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
            light: [0.0, 0.0, 1.0],
            corners: None,
        };
        let m = made(&recipe, &image, &mirrored, 64);
        // The body, left of centre in the image, is right of centre on the
        // mirrored face.
        assert_eq!(at(&a, 18, 32)[3], 255);
        assert_eq!(at(&m, 63 - 18, 32)[3], 255);
        assert!(at(&m, 18, 32)[3] < 255);
        assert_ne!(
            digest(&recipe, &face, 64, &image),
            digest(&recipe, &mirrored, 64, &image)
        );
    }

    /// **A sun's flare**: opaque white at its core, falling off along its
    /// profile, brighter along a ray than beside it.
    #[test]
    fn a_sun_is_its_profile_and_rays() {
        let image = Image::clear(32, 32);
        let mut recipe = disc_recipe();
        recipe.bodies.clear();
        recipe.gas.structure = 0.0;
        recipe.sun = Some(Sun {
            centre: [16.0, 16.0],
            core: 2.0,
            profile: vec![[0.0, 1.0], [8.0, 0.4], [14.0, 0.0]],
            rays: vec![Ray {
                direction: [1.0, 0.0],
                length: 30.0,
                width: 1.0,
                strength: 0.8,
            }],
        });
        let sun = made(
            &recipe,
            &image,
            &Face {
                texels: WHOLE,
                light: [0.0, 0.0, 1.0],
                corners: None,
            },
            64,
        );
        assert_eq!(at(&sun, 32, 32), [255, 255, 255, 255]);
        let ray = at(&sun, 32 + 20, 32)[3];
        let beside = at(&sun, 32, 32 + 20)[3];
        assert!(ray > beside + 25, "{ray} against {beside}");
        assert!(at(&sun, 2, 2)[3] < 5);
    }
}

/// **A trial of the generator outside the client**, for review sheets:
/// `MERCS_CELESTIAL_TRIAL=<folder>` holding `faces.json` (a list of
/// `{"name", "image", "texels", "light", "out"}`, `image` a raw RGBA file of
/// the original beside a `.size` of its width and height) writes each made
/// image as raw RGBA to `out`.
///
/// ```text
/// MERCS_CELESTIAL_TRIAL=<folder> cargo test --release -p mercs-texgen celestial_trial -- --ignored --nocapture
/// ```
#[cfg(all(test, feature = "instruments"))]
mod trial {
    use super::*;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        image: String,
        width: u32,
        height: u32,
        texels: [[f32; 2]; 4],
        light: [f32; 3],
        /// The face's corners about the eye, for bodies drawn round.
        #[serde(default)]
        corners: Option<[[f32; 3]; 4]>,
        out: String,
        #[serde(default)]
        size: Option<u32>,
        /// The recipe by the image's name where its key is not the
        /// archive's (an image read back from a PNG).
        #[serde(default)]
        recipe: Option<String>,
    }

    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a review tool: set MERCS_CELESTIAL_TRIAL"]
    fn celestial_trial() {
        // A review tool, not a check: the archive run (every ignored test)
        // names no trial folder, so there is nothing to review.
        let Ok(folder) = std::env::var("MERCS_CELESTIAL_TRIAL") else {
            println!("celestial trial: MERCS_CELESTIAL_TRIAL unset, nothing to review");
            return;
        };
        let folder = std::path::PathBuf::from(folder);
        let cases: Vec<Case> = serde_json::from_str(
            &std::fs::read_to_string(folder.join("faces.json")).expect("faces.json"),
        )
        .expect("cases");
        for case in cases {
            let rgba = std::fs::read(folder.join(&case.image)).expect("the original");
            let original = Image {
                width: case.width,
                height: case.height,
                rgba,
            };
            let key = crate::key::pixel_key(case.width as u16, case.height as u16, &original.rgba)
                .expect("a key")
                .hex();
            let recipe = recipe_for(&key)
                .or_else(|| {
                    let name = case.recipe.as_deref()?;
                    recipes().into_iter().find(|r| r.name == name)
                })
                .unwrap_or_else(|| panic!("{}: no recipe for {key}", case.name));
            let face = Face {
                texels: case.texels,
                light: case.light,
                corners: case.corners,
            };
            let started = std::time::Instant::now();
            let image = made(&recipe, &original, &face, case.size.unwrap_or(SIZE));
            std::fs::write(folder.join(&case.out), &image.rgba).expect("write");
            println!(
                "celestial trial: {} ({}) {}x{} in {:.2} s",
                case.name,
                recipe.name,
                image.width,
                image.height,
                started.elapsed().as_secs_f64()
            );
        }
    }
}
