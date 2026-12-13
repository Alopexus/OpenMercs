//! **The remade sky's layers** (task T5 of the Enhanced world and VR plan,
//! [ADR 0047](../../../docs/decisions/0047-remade-textures.md), section 6):
//! the panorama ring, the cloud sheet and the panels (sun, moon, planets)
//! made again at a higher resolution from their originals, by a committed
//! recipe per sky set.
//!
//! **What the original's backdrop is** (`docs/reverse-engineering/backdrop.md`):
//! one dome per mission (`skydome`, `skydomf` or `skydom1`), re-centred on
//! the camera every frame, drawn in front of the mission's flat sky fill. On
//! `skydome` it is a ring of sixteen upright faces 184,518 units out and
//! 93,993 high carrying four 128-texel images (the planet's mountains under
//! a haze that fades upward), one cloud sheet 113,651 units up tiling a
//! 64-texel image, and two panels (a sun and a moon). Every image has a
//! graded alpha quantised to sixteen levels, which is what bands the
//! original's haze.
//!
//! **What each generator keeps, and what it makes new:**
//!
//! - [`ring`]: the **silhouette** of the mountains (each column's height,
//!   interpolated smoothly and roughened only by a fraction of an original
//!   texel, so the layout reads as before), the haze's **profile** (its
//!   alpha and colour by height, averaged across the ring and smoothed so the
//!   sixteen bands become one gradient), and the mountains' **colour**,
//!   upscaled, with a ridged rock detail laid over it at the new resolution.
//! - [`clouds`]: the sheet's **pattern** (its alpha, upscaled periodically,
//!   so the clouds sit where the original's did), a fractal detail at the new
//!   resolution, and the same mean cover; its colour shaded lighter where the
//!   cloud is thick. It tiles exactly as the original's one repeat does, so
//!   the original's scroll moves it identically.
//! - [`panel`]: the image upscaled, its colour weighted by its alpha so a
//!   clear texel's stored colour never bleeds into the edge.
//!
//! **Deterministic**, as the rest of the crate: integer hashes, periodic
//! noise and the four arithmetic operations; no platform transcendental
//! (the crate's test reads this file too). The layers are made at a mission's
//! load and kept in the texture cache by [`digest`]; the recipes are
//! committed under `sky/` (beside `recipes/`, whose families a test reads), the images never are.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::noise::{fbm, ridged, salt, saturate};

/// The sky recipe format this crate reads.
pub const SKY_FORMAT: u32 = 1;

/// The sky generator's version: raised by any change that moves a byte of
/// any layer, which changes every [`digest`] and so every cached layer.
pub const SKY_GENERATOR_VERSION: u32 = 2;

/// How far under the strip's own top alpha level a ring texel may be and
/// still be mountain rather than haze: the originals store their mountains
/// at their top level, which is not 255 in every set (`gra`'s).
const MOUNTAIN_BELOW_TOP: u8 = 6;
/// The least top level a strip's mountains can have: under it the strip has
/// none, only haze.
const MOUNTAIN_LEAST: u8 = 160;

/// An image: straight RGBA, row-major from the top, sRGB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// An image of `width` by `height` texels, all clear.
    #[must_use]
    pub fn clear(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    fn texel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width as usize + x) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Whether the dimensions and the bytes agree and are not empty.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.rgba.len() == (self.width * self.height * 4) as usize
    }
}

/// The ring's recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RingRecipe {
    /// New texels per original texel, each way.
    pub scale: u32,
    /// How strongly the rock detail varies the mountains' brightness.
    pub detail: f32,
    /// The rock detail's first lattice, cells round the whole ring.
    pub cells: u32,
    /// How far the silhouette is roughened, in original texels.
    pub edge: f32,
    /// Rows the haze's profile is smoothed over, in original texels.
    pub smooth: u32,
}

impl Default for RingRecipe {
    fn default() -> Self {
        Self {
            scale: 8,
            detail: 0.35,
            cells: 96,
            edge: 0.35,
            smooth: 9,
        }
    }
}

/// The cloud sheet's recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CloudRecipe {
    /// Texels across one repeat of the original's sheet.
    pub size: u32,
    /// How strongly the fractal detail moves the cover.
    pub detail: f32,
    /// The detail's first lattice, cells across one repeat.
    pub cells: u32,
    pub octaves: u32,
    /// The cover's contrast about its middle, before its mean is restored.
    pub contrast: f32,
    /// How much lighter a thick cloud is than a thin one.
    pub shade: f32,
}

impl Default for CloudRecipe {
    fn default() -> Self {
        Self {
            size: 1024,
            detail: 0.6,
            cells: 8,
            octaves: 6,
            contrast: 1.3,
            shade: 0.35,
        }
    }
}

/// The panels' recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PanelRecipe {
    /// New texels per original texel, each way.
    pub scale: u32,
}

impl Default for PanelRecipe {
    fn default() -> Self {
        Self { scale: 4 }
    }
}

/// The look the device draws the layers with: terms of the shader, not of
/// any image, so they change nothing cached.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Look {
    /// The zenith's brightness against the mission's sky fill, which the
    /// sky keeps at the ring's top.
    pub zenith: f32,
    /// The sun's core, in multiples of white: the HDR part, mapped down.
    pub sun: f32,
    /// The sun's broad glow over the sky, in multiples of its colour.
    pub glow: f32,
    /// The glow's width, in degrees.
    pub glow_degrees: f32,
    /// A warm band along the horizon under the sun (dusk), in multiples of
    /// the sun's colour; 0 for none.
    pub horizon_glow: f32,
    /// Stars, 0 for none to 1 for a full field; drawn only where the sky
    /// fill is dark.
    pub stars: f32,
    /// How high the fog's band reaches above the horizon, in degrees.
    pub haze_degrees: f32,
    /// The cloud sheet's light: 1 draws its colour as made.
    pub cloud_light: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            zenith: 0.8,
            sun: 6.0,
            glow: 0.12,
            glow_degrees: 14.0,
            horizon_glow: 0.0,
            stars: 0.0,
            haze_degrees: 5.0,
            cloud_light: 1.0,
        }
    }
}

/// A sky set's recipe, as its file holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkyRecipe {
    /// [`SKY_FORMAT`].
    pub format: u32,
    /// The set's name: the planet prefix its images carry.
    pub name: String,
    /// The scenes that bind this set, for the reviewer.
    #[serde(default)]
    pub scenes: Vec<String>,
    /// The set's key: the pixel key (`crate::key`) of the ring's image on
    /// channel `0x15D`, or, with no ring, of the cloud sheet's.
    pub key: String,
    /// What the sky is, in a sentence.
    pub material: String,
    pub seed: u32,
    #[serde(default)]
    pub ring: RingRecipe,
    #[serde(default)]
    pub clouds: CloudRecipe,
    #[serde(default)]
    pub panels: PanelRecipe,
    #[serde(default)]
    pub look: Look,
}

/// Why a sky recipe was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkyRecipeError(pub String);

impl std::fmt::Display for SkyRecipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SkyRecipeError {}

impl SkyRecipe {
    /// The recipe a set with no file of its own is made by: every term at
    /// its default.
    #[must_use]
    pub fn fallback(key: &str) -> Self {
        Self {
            format: SKY_FORMAT,
            name: "default".to_owned(),
            scenes: Vec::new(),
            key: key.to_owned(),
            material: "the original's layers at a higher resolution, default terms".to_owned(),
            seed: 1,
            ring: RingRecipe::default(),
            clouds: CloudRecipe::default(),
            panels: PanelRecipe::default(),
            look: Look::default(),
        }
    }

    /// Parse and check a recipe.
    ///
    /// # Errors
    ///
    /// The text is not a recipe, or a term is out of its range.
    pub fn parse(text: &str) -> Result<Self, SkyRecipeError> {
        let recipe: Self =
            serde_json::from_str(text).map_err(|error| SkyRecipeError(error.to_string()))?;
        recipe.check()?;
        Ok(recipe)
    }

    /// The terms' ranges.
    ///
    /// # Errors
    ///
    /// The first term out of its range.
    pub fn check(&self) -> Result<(), SkyRecipeError> {
        let refuse = |what: &str| Err(SkyRecipeError(format!("{}: {what}", self.name)));
        if self.format != SKY_FORMAT {
            return refuse("an unknown format");
        }
        if self.key.len() != 64 || !self.key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return refuse("the key is not 64 hex digits");
        }
        if !(1..=16).contains(&self.ring.scale) || !(1..=16).contains(&self.panels.scale) {
            return refuse("a scale outside 1..=16");
        }
        if !self.clouds.size.is_power_of_two() || !(64..=4096).contains(&self.clouds.size) {
            return refuse("the cloud size is not a power of two in 64..=4096");
        }
        if self.clouds.cells == 0 || self.clouds.octaves == 0 || self.ring.cells == 0 {
            return refuse("a lattice of no cells");
        }
        Ok(())
    }
}

macro_rules! committed {
    ($($name:literal),* $(,)?) => {
        &[$((
            concat!($name, ".json"),
            include_str!(concat!("../sky/", $name, ".json")),
        )),*]
    };
}

/// Every committed sky recipe: its file under `sky/` and its text. A test
/// holds this list equal to the directory.
pub const RECIPES: &[(&str, &str)] = committed![
    "bet1", "bet2", "big1", "dom1", "dou1", "dow2", "gra1", "gra2", "iva1", "lut1", "lut3", "mcc1",
    "mcc2", "med1", "mou1", "myb1", "out1", "out3", "rec1", "rev1", "rog1", "sig1", "sol1", "sol3",
    "spa1", "spa2", "sur1", "tra1", "tra3", "wol1", "wou1",
];

/// The committed recipes, parsed.
///
/// # Panics
///
/// A committed recipe does not parse; a test holds that none does.
#[must_use]
pub fn recipes() -> Vec<SkyRecipe> {
    RECIPES
        .iter()
        .map(|(name, text)| {
            SkyRecipe::parse(text).unwrap_or_else(|error| panic!("sky/{name}: {error}"))
        })
        .collect()
}

/// The committed recipe for a set's key, or `None`.
#[must_use]
pub fn recipe_for(key: &str) -> Option<SkyRecipe> {
    recipes()
        .into_iter()
        .find(|recipe| recipe.key.eq_ignore_ascii_case(key))
}

/// **The cache's name for a layer**: the generator's version, the recipe
/// and the original's bytes, hashed, so a change to any of them makes the
/// layer again.
#[must_use]
pub fn digest(recipe: &SkyRecipe, layer: &str, original: &Image) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"openmercs-sky");
    hash.update(SKY_GENERATOR_VERSION.to_le_bytes());
    hash.update(layer.as_bytes());
    let terms = serde_json::to_string(&(recipe.seed, &recipe.ring, &recipe.clouds, &recipe.panels))
        .unwrap_or_default();
    hash.update(terms.as_bytes());
    hash.update(original.width.to_le_bytes());
    hash.update(original.height.to_le_bytes());
    hash.update(&original.rgba);
    hash.finalize().into()
}

/// The file a layer is kept in under a cache root.
#[must_use]
pub fn cache_path(root: &Path, digest: &[u8; 32]) -> PathBuf {
    let mut name = String::with_capacity(70);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(name, "{byte:02x}");
    }
    root.join("sky").join(format!("{name}.rgba"))
}

/// The file's first eight bytes.
const MAGIC: &[u8; 8] = b"OMSKY001";

/// **A layer from the cache under `root`, or made by `make` and kept
/// there.** A cache that cannot be read or written is not an error: the
/// layer is made. `true` beside it when it was read.
pub fn cached(
    root: Option<&Path>,
    digest: &[u8; 32],
    make: impl FnOnce() -> Image,
) -> (Image, bool) {
    if let Some(root) = root {
        let path = cache_path(root, digest);
        if let Ok(bytes) = std::fs::read(&path)
            && bytes.len() > 16
            && &bytes[..8] == MAGIC
        {
            let width = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
            let height = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
            let image = Image {
                width,
                height,
                rgba: bytes[16..].to_vec(),
            };
            if image.is_consistent() {
                return (image, true);
            }
        }
    }
    let image = make();
    if let Some(root) = root {
        let path = cache_path(root, digest);
        let mut bytes = Vec::with_capacity(16 + image.rgba.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&image.width.to_le_bytes());
        bytes.extend_from_slice(&image.height.to_le_bytes());
        bytes.extend_from_slice(&image.rgba);
        if let Some(dir) = path.parent()
            && std::fs::create_dir_all(dir).is_ok()
        {
            let partial = path.with_extension(format!("partial-{}", std::process::id()));
            if std::fs::write(&partial, &bytes).is_ok() && std::fs::rename(&partial, &path).is_err()
            {
                let _ = std::fs::remove_file(&partial);
            }
        }
    }
    (image, false)
}

/// Catmull-Rom weights for a fraction `t` in `[0, 1)`.
fn weights(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

/// A Catmull-Rom sample of a `width` by `height` grid of `out.len()`
/// floats a texel at a point in its texels (centres at `i + 0.5`), wrapping
/// across `x`, and across `y` too when `wrap_y`, clamping otherwise.
pub(crate) fn cubic(
    grid: &[f32],
    width: usize,
    height: usize,
    x: f32,
    y: f32,
    wrap_y: bool,
    out: &mut [f32],
) {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (wx, wy) = (weights(x - x0), weights(y - y0));
    let (x0, y0) = (x0 as i64, y0 as i64);
    let channels = out.len();
    for value in out.iter_mut() {
        *value = 0.0;
    }
    for (j, wyj) in wy.iter().enumerate() {
        let row = y0 - 1 + j as i64;
        let row = if wrap_y {
            row.rem_euclid(height as i64) as usize
        } else {
            row.clamp(0, height as i64 - 1) as usize
        };
        for (i, wxi) in wx.iter().enumerate() {
            let column = (x0 - 1 + i as i64).rem_euclid(width as i64) as usize;
            let w = wyj * wxi;
            let at = (row * width + column) * channels;
            for (c, value) in out.iter_mut().enumerate() {
                *value += w * grid[at + c];
            }
        }
    }
}

/// Rows `0..height` made `threads` at a time by `row(y, out)`, into an
/// image `width` across: the bytes do not depend on the thread count.
pub(crate) fn by_rows(
    width: u32,
    height: u32,
    threads: usize,
    row: impl Fn(usize, &mut [u8]) + Sync,
) -> Image {
    let mut image = Image::clear(width, height);
    let stride = width as usize * 4;
    let rows_each = (height as usize).div_ceil(threads.max(1)).max(1);
    std::thread::scope(|scope| {
        for (chunk, rows) in image.rgba.chunks_mut(stride * rows_each).enumerate() {
            let row = &row;
            scope.spawn(move || {
                for (k, out) in rows.chunks_mut(stride).enumerate() {
                    row(chunk * rows_each + k, out);
                }
            });
        }
    });
    image
}

pub(crate) fn byte(value: f32) -> u8 {
    (saturate(value) * 255.0 + 0.5).floor() as u8
}

pub(crate) fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// **The panorama ring** from its original strip (the ring unrolled,
/// column 0 at the azimuth the caller chose and row 0 at the ring's top),
/// `recipe.ring.scale` times larger each way. See the module's head for what
/// it keeps.
#[must_use]
pub fn ring(strip: &Image, recipe: &SkyRecipe) -> Image {
    ring_on(strip, recipe, threads())
}

/// **Each column's mountain**, from the strip's base up, in texels: the
/// run of texels at the strip's top alpha level. What [`ring`] keeps as
/// the silhouette, and the modern sky's distant range (N13) reads.
#[must_use]
pub fn silhouette(strip: &Image) -> Vec<f32> {
    let (w, h) = (strip.width as usize, strip.height as usize);
    let top = strip.rgba.chunks_exact(4).map(|t| t[3]).max().unwrap_or(0);
    let mountain = if top >= MOUNTAIN_LEAST {
        top - MOUNTAIN_BELOW_TOP
    } else {
        u8::MAX
    };
    let mut heights = vec![0.0f32; w];
    for (x, height) in heights.iter_mut().enumerate() {
        let mut rows = 0;
        while rows < h && strip.texel(x, h - 1 - rows)[3] >= mountain {
            rows += 1;
        }
        *height = rows as f32;
    }
    heights
}

/// **Each column's mountain through its holes** (wave 5, W13, the owner's
/// flight note on gra1scn1's spire collapsing at due west): as
/// [`silhouette`], but a run of at most `holes` texels under the mountain
/// level with mountain above it does not end the column. A painted ring
/// holds odd texels a step under its top alpha level inside a mountain
/// (`SKYDOME`'s ring, column 245 of the 1,024: one texel at 248 against a
/// level of 249, thirteen texels up a needle 86 tall), and [`silhouette`]
/// stops there.
#[must_use]
pub fn silhouette_through(strip: &Image, holes: usize) -> Vec<f32> {
    let (w, h) = (strip.width as usize, strip.height as usize);
    let top = strip.rgba.chunks_exact(4).map(|t| t[3]).max().unwrap_or(0);
    let mountain = if top >= MOUNTAIN_LEAST {
        top - MOUNTAIN_BELOW_TOP
    } else {
        u8::MAX
    };
    let mut heights = vec![0.0f32; w];
    for (x, height) in heights.iter_mut().enumerate() {
        let is = |rows: usize| strip.texel(x, h - 1 - rows)[3] >= mountain;
        let mut rows = 0;
        loop {
            while rows < h && is(rows) {
                rows += 1;
            }
            // Past a hole of at most `holes` texels, to mountain again.
            match (rows + 1..(rows + 1 + holes).min(h)).find(|&r| is(r)) {
                Some(resume) => rows = resume,
                None => break,
            }
        }
        *height = rows as f32;
    }
    heights
}

/// [`ring`] on exactly `threads` threads.
#[must_use]
pub fn ring_on(strip: &Image, recipe: &SkyRecipe, threads: usize) -> Image {
    let (w, h) = (strip.width as usize, strip.height as usize);
    let terms = &recipe.ring;
    let scale = terms.scale.max(1);
    // Each column's mountain, from the base up, in texels: the texels at
    // the strip's top alpha level.
    let heights = silhouette(strip);
    // The haze's profile by row: its mean alpha over the haze's texels, and
    // its colour weighted by alpha.
    let mut alpha = vec![0.0f32; h];
    let mut colour = vec![[0.0f32; 3]; h];
    let mut last = [0.5f32; 3];
    for y in 0..h {
        let (mut a_sum, mut n, mut c_sum) = (0.0f32, 0.0f32, [0.0f32; 3]);
        for (x, height) in heights.iter().enumerate() {
            if (h - y) as f32 <= *height {
                continue;
            }
            let t = strip.texel(x, y);
            let a = f32::from(t[3]) / 255.0;
            a_sum += a;
            n += 1.0;
            for c in 0..3 {
                c_sum[c] += a * f32::from(t[c]) / 255.0;
            }
        }
        alpha[y] = if n > 0.0 { a_sum / n } else { 1.0 };
        if a_sum > 0.0 {
            last = c_sum.map(|c| c / a_sum);
        }
        colour[y] = last;
    }
    // Smoothed over the recipe's rows, which turns the sixteen bands into one
    // gradient.
    let reach = (terms.smooth / 2) as i64;
    let smooth = |values: &dyn Fn(usize) -> f32| -> Vec<f32> {
        (0..h)
            .map(|y| {
                let mut sum = 0.0;
                let mut n = 0.0;
                for k in -reach..=reach {
                    let row = (y as i64 + k).clamp(0, h as i64 - 1) as usize;
                    sum += values(row);
                    n += 1.0;
                }
                sum / n
            })
            .collect()
    };
    let haze_alpha = smooth(&|y| alpha[y]);
    let haze_colour: [Vec<f32>; 3] = std::array::from_fn(|c| smooth(&|y| colour[y][c]));
    // The mountains' colour, carried up past the silhouette so an
    // interpolation at the edge does not take the haze's.
    let mut rock = vec![0.0f32; w * h * 3];
    for (x, height) in heights.iter().enumerate() {
        let top = h - *height as usize;
        for y in 0..h {
            let source = if *height == 0.0 {
                None
            } else {
                Some(strip.texel(x, y.max(top)))
            };
            for c in 0..3 {
                rock[(y * w + x) * 3 + c] = match source {
                    Some(t) => f32::from(t[c]) / 255.0,
                    None => haze_colour[c][y],
                };
            }
        }
    }
    let width = strip.width * scale;
    let height = strip.height * scale;
    let seed = recipe.seed;
    let s = scale as f32;
    by_rows(width, height, threads, |row, out| {
        let yo = (row as f32 + 0.5) / s;
        let above_base = h as f32 - yo;
        let profile = |values: &[f32]| {
            let t = (yo - 0.5).clamp(0.0, (h - 1) as f32);
            let i = t.floor() as usize;
            let next = (i + 1).min(h - 1);
            values[i] + (values[next] - values[i]) * (t - i as f32)
        };
        let ha = profile(&haze_alpha);
        let hc = [
            profile(&haze_colour[0]),
            profile(&haze_colour[1]),
            profile(&haze_colour[2]),
        ];
        let mut sample = [0.0f32; 3];
        let mut edge = [0.0f32];
        for (column, texel) in out.chunks_exact_mut(4).enumerate() {
            let xo = (column as f32 + 0.5) / s;
            let u = column as f32 / width as f32;
            cubic(&heights, w, 1, xo, 0.5, false, &mut edge);
            let rough = ridged(u, 0.5, terms.cells * 4, 4, 0.5, salt(seed, 1)) * 2.0 - 1.0;
            let mountain = edge[0] + rough * terms.edge;
            let cover = saturate((mountain - above_base) * s + 0.5);
            cubic(&rock, w, h, xo, yo, false, &mut sample);
            let v = row as f32 / height as f32 * (h as f32 / w as f32);
            let grain = ridged(u, v, terms.cells, 5, 0.55, salt(seed, 2));
            let light = 1.0 + terms.detail * (grain - 0.5);
            let a = cover + (1.0 - cover) * ha;
            for c in 0..3 {
                let rock = saturate(sample[c] * light);
                let mixed = if a > 0.0 {
                    (cover * rock + (1.0 - cover) * ha * hc[c]) / a
                } else {
                    hc[c]
                };
                texel[c] = byte(mixed);
            }
            texel[3] = byte(a);
        }
    })
}

/// Colour weighted by alpha, and alpha, as floats: four a texel.
fn premultiplied(image: &Image) -> Vec<f32> {
    image
        .rgba
        .chunks_exact(4)
        .flat_map(|t| {
            let a = f32::from(t[3]) / 255.0;
            [
                a * f32::from(t[0]) / 255.0,
                a * f32::from(t[1]) / 255.0,
                a * f32::from(t[2]) / 255.0,
                a,
            ]
        })
        .collect()
}

/// A periodic binomial blur (`1 4 6 4 1`, each way) of a grid of four
/// floats a texel.
fn soften(grid: &[f32], w: usize, h: usize) -> Vec<f32> {
    const TAPS: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let pass = |source: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; source.len()];
        for y in 0..h {
            for x in 0..w {
                for (k, tap) in TAPS.iter().enumerate() {
                    let offset = k as i64 - 2;
                    let (sx, sy) = if horizontal {
                        ((x as i64 + offset).rem_euclid(w as i64) as usize, y)
                    } else {
                        (x, (y as i64 + offset).rem_euclid(h as i64) as usize)
                    };
                    for c in 0..4 {
                        out[(y * w + x) * 4 + c] += tap * source[(sy * w + sx) * 4 + c];
                    }
                }
            }
        }
        out
    };
    pass(&pass(grid, true), false)
}

/// The mean colour of an image's covered texels, weighted by alpha.
fn mean_colour(image: &Image) -> [f32; 3] {
    let mut sum = [0.0f32; 4];
    for t in image.rgba.chunks_exact(4) {
        let a = f32::from(t[3]) / 255.0;
        for c in 0..3 {
            sum[c] += a * f32::from(t[c]) / 255.0;
        }
        sum[3] += a;
    }
    if sum[3] > 0.0 {
        [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]]
    } else {
        [0.5; 3]
    }
}

/// **The cloud sheet**, one repeat of the original's at
/// `recipe.clouds.size` texels square, tiling. See the module's head.
#[must_use]
pub fn clouds(sheet: &Image, recipe: &SkyRecipe) -> Image {
    clouds_on(sheet, recipe, threads())
}

/// [`clouds`] on exactly `threads` threads.
#[must_use]
pub fn clouds_on(sheet: &Image, recipe: &SkyRecipe, threads: usize) -> Image {
    let terms = &recipe.clouds;
    let (w, h) = (sheet.width as usize, sheet.height as usize);
    // Softened first, at the original's resolution, so the sixteen levels
    // its alpha is stored in do not survive as plateaus.
    let grid = soften(&premultiplied(sheet), w, h);
    let mean = mean_colour(sheet);
    let n = terms.size;
    let (sx, sy) = (w as f32 / n as f32, h as f32 / n as f32);
    let seed = recipe.seed;
    // The cover before its mean is restored: the original's, moved by the
    // detail most where it is neither clear nor solid.
    let cover = |x: usize, y: usize, sample: &mut [f32; 4]| -> f32 {
        cubic(
            &grid,
            w,
            h,
            (x as f32 + 0.5) * sx,
            (y as f32 + 0.5) * sy,
            true,
            sample,
        );
        let base = saturate(sample[3]);
        let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
        let detail = fbm(u, v, terms.cells, terms.octaves, 0.55, salt(seed, 3));
        let edge = 4.0 * base * (1.0 - base) + 0.15;
        let moved = base + terms.detail * detail * edge;
        saturate((moved - 0.5) * terms.contrast + 0.5)
    };
    // The original's mean cover, and the made one's, measured on a lattice
    // a sixteenth as fine, which is what the shift restores.
    let original_mean = grid.chunks_exact(4).map(|t| t[3]).sum::<f32>() / (w * h) as f32;
    let step = (n / 64).max(1) as usize;
    let mut sum = 0.0f32;
    let mut count = 0.0f32;
    let mut sample = [0.0f32; 4];
    for y in (0..n as usize).step_by(step) {
        for x in (0..n as usize).step_by(step) {
            sum += cover(x, y, &mut sample);
            count += 1.0;
        }
    }
    let shift = original_mean - sum / count;
    by_rows(n, n, threads, |y, out| {
        let mut sample = [0.0f32; 4];
        for (x, texel) in out.chunks_exact_mut(4).enumerate() {
            let a = saturate(cover(x, y, &mut sample) + shift);
            let base = if sample[3] > 0.02 {
                [
                    sample[0] / sample[3],
                    sample[1] / sample[3],
                    sample[2] / sample[3],
                ]
            } else {
                mean
            };
            let light = 1.0 - terms.shade * 0.5 + terms.shade * a;
            for c in 0..3 {
                texel[c] = byte(base[c] * light);
            }
            texel[3] = byte(a);
        }
    })
}

/// **A panel** (a sun, a moon, a planet), `recipe.panels.scale` times
/// larger each way, wrapping as the original's coordinates do.
#[must_use]
pub fn panel(image: &Image, recipe: &SkyRecipe) -> Image {
    let (w, h) = (image.width as usize, image.height as usize);
    let grid = premultiplied(image);
    let scale = recipe.panels.scale.max(1);
    let s = scale as f32;
    let mean = mean_colour(image);
    by_rows(
        image.width * scale,
        image.height * scale,
        threads(),
        |y, out| {
            let mut sample = [0.0f32; 4];
            for (x, texel) in out.chunks_exact_mut(4).enumerate() {
                cubic(
                    &grid,
                    w,
                    h,
                    (x as f32 + 0.5) / s,
                    (y as f32 + 0.5) / s,
                    true,
                    &mut sample,
                );
                let a = saturate(sample[3]);
                for c in 0..3 {
                    texel[c] = byte(if a > 0.02 { sample[c] / a } else { mean[c] });
                }
                texel[3] = byte(a);
            }
        },
    )
}

/// The colour of a panel's brightest part, weighted by alpha: what a sun
/// panel says its light is.
#[must_use]
pub fn core_colour(image: &Image) -> [u8; 3] {
    let mut best = 0u32;
    for t in image.rgba.chunks_exact(4) {
        if t[3] >= 128 {
            best = best.max(u32::from(t[0]) + u32::from(t[1]) + u32::from(t[2]));
        }
    }
    let mut sum = [0u64; 3];
    let mut n = 0u64;
    for t in image.rgba.chunks_exact(4) {
        let total = u32::from(t[0]) + u32::from(t[1]) + u32::from(t[2]);
        if t[3] >= 128 && total * 10 >= best * 8 {
            for c in 0..3 {
                sum[c] += u64::from(t[c]);
            }
            n += 1;
        }
    }
    if n == 0 {
        return [255, 255, 255];
    }
    sum.map(|s| (s / n) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe() -> SkyRecipe {
        let mut recipe = SkyRecipe::fallback(&"0".repeat(64));
        recipe.ring.scale = 4;
        recipe.clouds.size = 128;
        recipe
    }

    /// A strip of mountains under a banded haze, as the originals are.
    fn strip(width: u32, height: u32) -> Image {
        let mut image = Image::clear(width, height);
        for y in 0..height {
            for x in 0..width {
                let mountain = 20 + (x * 7 % 13) + if x % 32 < 16 { 10 } else { 0 };
                let above = height - y;
                let i = ((y * width + x) * 4) as usize;
                if above <= mountain {
                    image.rgba[i..i + 4].copy_from_slice(&[90, 80, 70, 255]);
                } else {
                    // Sixteen bands, fading to clear at the top.
                    let band = (y * 16 / height) as u8;
                    image.rgba[i..i + 4].copy_from_slice(&[150, 170, 220, band * 17]);
                }
            }
        }
        image
    }

    /// **A hole in a mountain does not end its column** (W13): one texel a
    /// step under the level thirteen up a 40-texel column reads 13 by
    /// [`silhouette`] and 40 through holes of one; a hole of three is the
    /// column's end even through two; with no holes allowed, the two agree
    /// on every column of a strip.
    #[test]
    fn a_hole_in_a_mountain_does_not_end_its_column() {
        let mut image = strip(64, 64);
        let level = |x: usize, row: usize| (((63 - row) * 64 + x) * 4) + 3;
        let x = 5;
        let mountain = 20 + (5 * 7 % 13) + 10;
        assert_eq!(silhouette(&image)[x], mountain as f32);
        let at = level(x, 13);
        image.rgba[at] = 248;
        assert_eq!(silhouette(&image)[x], 13.0);
        assert_eq!(silhouette_through(&image, 1)[x], mountain as f32);
        for row in 14..16 {
            let at = level(x, row);
            image.rgba[at] = 248;
        }
        assert_eq!(silhouette_through(&image, 2)[x], 13.0, "a hole of three");
        assert_eq!(silhouette_through(&image, 3)[x], mountain as f32);
        let plain = strip(64, 64);
        assert_eq!(silhouette_through(&plain, 0), silhouette(&plain));
        assert_eq!(silhouette_through(&plain, 2), silhouette(&plain));
    }

    /// **Every committed recipe parses**, names a key no other does, and
    /// keeps its terms in range.
    #[test]
    fn every_committed_recipe_parses() {
        let all = recipes();
        assert!(!all.is_empty());
        let mut keys: Vec<_> = all.iter().map(|r| r.key.to_ascii_lowercase()).collect();
        keys.sort();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len(), "two recipes share a key");
    }

    /// **The list is the directory**: every file under `sky/` is listed,
    /// once.
    #[test]
    fn the_list_is_the_directory() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sky");
        let mut on_disk: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        on_disk.sort();
        let mut listed: Vec<String> = RECIPES.iter().map(|(n, _)| (*n).to_owned()).collect();
        listed.sort();
        assert_eq!(on_disk, listed);
    }

    /// **The ring keeps the original's silhouette**: each original column's
    /// mountain stands within one original texel of where it stood, its
    /// mountain is opaque and the haze above it is never more opaque than
    /// the mountain.
    #[test]
    fn the_ring_keeps_the_silhouette() {
        let original = strip(64, 64);
        let made = ring_on(&original, &recipe(), 3);
        assert_eq!((made.width, made.height), (256, 256));
        for x in 0..64u32 {
            let mountain = 20 + (x * 7 % 13) + if x % 32 < 16 { 10 } else { 0 };
            // Down the middle of the original column.
            let column = x * 4 + 2;
            let mut top = None;
            for y in 0..256u32 {
                if made.texel(column as usize, y as usize)[3] >= 250 {
                    top = Some(y);
                    break;
                }
            }
            let top = top.expect("a mountain");
            let made_height = (256 - top) as f32 / 4.0;
            assert!(
                (made_height - mountain as f32).abs() <= 1.5,
                "column {x}: {made_height} against {mountain}"
            );
        }
    }

    /// **A set whose mountains are stored under 255** (`gra`'s) keeps them:
    /// the mountain is the strip's own top level.
    #[test]
    fn mountains_under_full_alpha_are_mountains() {
        let mut original = strip(64, 64);
        for t in original.rgba.chunks_exact_mut(4) {
            if t[3] == 255 {
                t[3] = 238;
            } else {
                t[3] = t[3].min(220);
            }
        }
        let made = ring_on(&original, &recipe(), 2);
        // Column 0's mountain is 30 texels high: its middle row is opaque.
        let column = 2usize;
        let row = (64 - 15) * 4;
        assert!(
            made.texel(column, row)[3] >= 250,
            "{:?}",
            made.texel(column, row)
        );
    }

    /// **The haze's bands become one gradient**: down a column of haze, no
    /// step between neighbouring rows is as large as one of the original's
    /// sixteen bands.
    #[test]
    fn the_haze_is_one_gradient() {
        let original = strip(64, 64);
        let made = ring_on(&original, &recipe(), 2);
        let column = 33 * 4 + 1;
        let mut worst = 0i32;
        for y in 1..90usize {
            let a = i32::from(made.texel(column, y)[3]);
            let b = i32::from(made.texel(column, y - 1)[3]);
            worst = worst.max((a - b).abs());
        }
        assert!(worst < 17, "a step of {worst}");
    }

    /// **The clouds tile**, keep the original's mean cover within two
    /// percent, and the bytes do not depend on the thread count.
    #[test]
    fn the_clouds_tile_and_keep_their_cover() {
        let mut sheet = Image::clear(16, 16);
        for (i, t) in sheet.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 16, i / 16);
            t.copy_from_slice(&[
                200,
                200,
                210,
                if (x / 4 + y / 4) % 2 == 0 { 220 } else { 30 },
            ]);
        }
        let made = clouds_on(&sheet, &recipe(), 1);
        assert_eq!(made, clouds_on(&sheet, &recipe(), 5));
        let mean = |image: &Image| {
            image
                .rgba
                .chunks_exact(4)
                .map(|t| f32::from(t[3]))
                .sum::<f32>()
                / (image.rgba.len() / 4) as f32
        };
        assert!((mean(&made) - mean(&sheet)).abs() < 255.0 * 0.02);
        let n = made.width as usize;
        // The mean step across the seam is the mean step between
        // neighbouring columns inside, to within a half.
        let (mut seam, mut inside) = (0.0f64, 0.0f64);
        for y in 0..n {
            let a = |x: usize| f64::from(made.texel(x, y)[3]);
            seam += (a(0) - a(n - 1)).abs();
            for x in 1..n {
                inside += (a(x) - a(x - 1)).abs();
            }
        }
        let (seam, inside) = (seam / n as f64, inside / (n * (n - 1)) as f64);
        assert!(seam <= inside * 1.5, "seam {seam} against {inside}");
    }

    /// **The same recipe and original give the same digest, and a change
    /// to either another.**
    #[test]
    fn the_digest_follows_the_recipe_and_the_original() {
        let original = strip(32, 32);
        let a = digest(&recipe(), "ring", &original);
        assert_eq!(a, digest(&recipe(), "ring", &original));
        let mut other = recipe();
        other.ring.detail += 0.1;
        assert_ne!(a, digest(&other, "ring", &original));
        let mut changed = original.clone();
        changed.rgba[0] ^= 1;
        assert_ne!(a, digest(&recipe(), "ring", &changed));
        assert_ne!(a, digest(&recipe(), "clouds", &original));
        // The look is the shader's and is not in the digest.
        let mut look = recipe();
        look.look.sun += 1.0;
        assert_eq!(a, digest(&look, "ring", &original));
    }

    /// **A layer made once is read back from the cache**, byte for byte.
    #[test]
    fn a_layer_is_kept_and_read_back() {
        let root = std::env::temp_dir().join(format!("mercs-sky-cache-{}", std::process::id()));
        let original = strip(16, 16);
        let key = digest(&recipe(), "ring", &original);
        let (made, read) = cached(Some(&root), &key, || ring_on(&original, &recipe(), 1));
        assert!(!read);
        let (again, read) = cached(Some(&root), &key, || Image::clear(1, 1));
        assert!(read);
        assert_eq!(made, again);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A sun panel's core colour is its brightest texels'.
    #[test]
    fn a_suns_core_is_its_brightest_part() {
        let mut image = Image::clear(4, 1);
        image.rgba = vec![
            255, 140, 20, 255, 250, 130, 10, 255, 40, 20, 0, 255, 255, 255, 255, 0,
        ];
        assert_eq!(core_colour(&image), [252, 135, 15]);
    }
}
