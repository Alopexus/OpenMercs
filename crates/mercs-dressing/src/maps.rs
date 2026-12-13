//! The props' PBR maps, generated: bark, rock and a foliage atlas per biome.
//!
//! **The remade Mechs' convention (ADR 0043)**, so D3 can shade a prop with
//! the remade pipeline's lighting:
//!
//! - `albedo`: sRGB colour. Its alpha is coverage on the foliage atlas (a
//!   cut-out at one half) and 255 on the opaque maps;
//! - `normal`: tangent space, +X right and +Y up the image, as Blender bakes
//!   and glTF reads, which is what `remade.wgsl` and `shell_world.wgsl` take;
//! - `orm`: red occlusion, green roughness, blue metal (always 0 here).
//!
//! Bark and rock **tile on both axes** (built from the periodic noise in
//! [`crate::noise`]), so a trunk's or a rock's coordinates may run past one.
//! The foliage atlas does not tile: it is cells a card samples inside, four
//! rows of four ([`ATLAS_GRID`]), laid out as [`FoliageCell`] says.

use crate::noise::{cells_tile2, fbm_tile2, tile2};
use crate::rng::{Rng, mix};

/// Three maps of one size, row-major from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct Maps {
    pub size: u32,
    pub albedo: Vec<[u8; 4]>,
    pub normal: Vec<[u8; 4]>,
    pub orm: Vec<[u8; 4]>,
}

impl Maps {
    /// Every byte of the three maps, for a fingerprint.
    pub fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.albedo
            .iter()
            .chain(&self.normal)
            .chain(&self.orm)
            .flat_map(|p| p.iter().copied())
    }
}

/// A colour as authored, in sRGB bytes.
pub type Srgb = [u8; 3];

fn to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

fn linear(c: Srgb) -> [f32; 3] {
    c.map(to_linear)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn mul3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn srgb4(c: [f32; 3], alpha: u8) -> [u8; 4] {
    [to_srgb(c[0]), to_srgb(c[1]), to_srgb(c[2]), alpha]
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit_byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// A tangent-space normal map from a height field in texels. `wrap` reads
/// across the edges (a tiling map); otherwise the edge texel repeats.
#[must_use]
pub fn normals_from_height(size: u32, height: &[f32], strength: f32, wrap: bool) -> Vec<[u8; 4]> {
    let n = size as i64;
    let at = |x: i64, y: i64| -> f32 {
        let (x, y) = if wrap {
            (x.rem_euclid(n), y.rem_euclid(n))
        } else {
            (x.clamp(0, n - 1), y.clamp(0, n - 1))
        };
        height[(y * n + x) as usize]
    };
    let mut out = Vec::with_capacity(height.len());
    for y in 0..n {
        for x in 0..n {
            let dx = (at(x + 1, y) - at(x - 1, y)) * 0.5 * strength;
            // Rows run down the image and +Y runs up it.
            let dy_up = -(at(x, y + 1) - at(x, y - 1)) * 0.5 * strength;
            let (nx, ny, nz) = (-dx, -dy_up, 1.0f32);
            let l = (nx * nx + ny * ny + nz * nz).sqrt();
            out.push([
                unit_byte(nx / l * 0.5 + 0.5),
                unit_byte(ny / l * 0.5 + 0.5),
                unit_byte(nz / l * 0.5 + 0.5),
                255,
            ]);
        }
    }
    out
}

/// What a biome's bark looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarkLook {
    pub dark: Srgb,
    pub light: Srgb,
    /// Ridges round the trunk, one tile across.
    pub ridges: i64,
    /// Lichen or ash patches, and how much of the bark they cover.
    pub patch: Srgb,
    pub patch_cover: f32,
    pub roughness: f32,
}

/// What a biome's rock looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RockLook {
    pub dark: Srgb,
    pub light: Srgb,
    /// Horizontal banding, `0` for none (granite) to `1` (sandstone).
    pub strata: f32,
    /// Gas bubbles, `0` for none to `1` (scoria).
    pub vesicles: f32,
    /// Dust, moss, frost or ash in patches, and how much.
    pub cover: Srgb,
    pub cover_amount: f32,
    pub roughness: f32,
}

/// What a biome's leaves, needles, twigs and grass look like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoliageLook {
    pub leaf: [Srgb; 2],
    pub needle: [Srgb; 2],
    pub twig: Srgb,
    /// The grass blade at its foot and at its tip.
    pub grass: [Srgb; 2],
    /// **The ground cover's cells** (item 11, ADR 0201): a dry grass blade
    /// at its foot and its tip (its seed heads a paler straw of the tip).
    pub dry: [Srgb; 2],
    /// A fern frond's leaflets, near its stalk and at its tip.
    pub frond: [Srgb; 2],
    /// A broad-leaved weed's leaf, dark and light.
    pub weed: [Srgb; 2],
    /// A meadow flower's petals, three colours a head takes one of.
    pub bloom: [Srgb; 3],
    /// **The meadow's eight further cells** (round twenty-two, the owner's
    /// "a good bit more variety"; ADR 0201 section 10), painted only where a
    /// biome has them (the grassland), so every other biome's atlas is
    /// painted to the byte as before.
    pub meadow: Option<MeadowLook>,
    /// Whitening toward the tips (frost), `0` to `1`.
    pub frost: f32,
    /// Leaves per cluster, a density.
    pub leaves: u32,
    /// Leaf width against length: broad near 0.45, narrow near 0.15.
    pub leaf_width: f32,
    pub roughness: f32,
}

/// **The colours of the meadow's further cells** (ADR 0201 section 10):
/// each pair a foot and a tip, or a dark and a light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeadowLook {
    /// Tall wispy blades, their tips going to straw.
    pub wisp: [Srgb; 2],
    /// Ripe seed heads and dry stems.
    pub straw: Srgb,
    /// Dry orange-brown blades.
    pub rust: [Srgb; 2],
    /// A dock leaf, and its red midrib and stalk.
    pub dock: [Srgb; 2],
    /// A thistle's grey-green leaves, its purple head, a teasel's brown.
    pub thistle: [Srgb; 3],
    /// A bracken frond near its stalk and at its tips.
    pub bracken: [Srgb; 2],
    /// Flower spikes, three colours a spike takes one of.
    pub spike: [Srgb; 3],
    /// A bush's leaves, deep inside and lit on top.
    pub bush: [Srgb; 2],
}

/// **The foliage atlas's cells a side** (item 11, ADR 0201): sixteen cells
/// in four rows of four, each the size the four cells of D1's atlas were (a
/// quarter of the atlas's side, 512 texels at the default 2048), so the
/// first four are painted texel for texel as before; the ground cover's
/// four follow, and the last eight are left clear for the set pieces.
pub const ATLAS_GRID: u32 = 4;

/// The foliage atlas's cells. A card's coordinates stay inside one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoliageCell {
    Leaves = 0,
    Needles = 1,
    Twigs = 2,
    Grass = 3,
    /// Dry grass blades, some with a seed head (item 11).
    DryGrass = 4,
    /// A fern frond: a stalk and its leaflets (item 11).
    Frond = 5,
    /// One broad weed leaf, its midrib and veins (item 11).
    Weed = 6,
    /// Meadow flowers: stems, a few leaves, a head on each (item 11).
    Bloom = 7,
    /// The meadow's further eight (ADR 0201 section 10), painted where a
    /// biome's look has them ([`FoliageLook::meadow`]): tall wispy blades.
    Wisps = 8,
    /// Grass stems with nodding seed heads.
    Panicle = 9,
    /// Dry orange-brown blades, broad and curling.
    Rust = 10,
    /// A dock's long leaf, its red midrib.
    Dock = 11,
    /// Thistle and teasel stems, spiny leaves, their heads.
    Thistle = 12,
    /// A bracken frond: a triangle of pinnae, each of leaflets.
    Bracken = 13,
    /// Flower spikes over a few leaves.
    Spike = 14,
    /// A dense mass of small leaves, for a bush's cards.
    Leafmass = 15,
}

impl FoliageCell {
    /// The cell's rectangle in texture coordinates, `[u0, v0, u1, v1]` with
    /// `v` down the image as glTF has it, inset a hundredth of the cell (as
    /// D1's four were) so a mip does not bleed its neighbour in.
    #[must_use]
    pub fn rect(self) -> [f32; 4] {
        let k = self as u32;
        let side = 1.0 / ATLAS_GRID as f32;
        let u0 = (k % ATLAS_GRID) as f32 * side;
        let v0 = (k / ATLAS_GRID) as f32 * side;
        let inset = 0.01 * side;
        [u0 + inset, v0 + inset, u0 + side - inset, v0 + side - inset]
    }

    /// A point of the cell from cell coordinates `s` across and `t` up from
    /// the cell's foot, both `0..1`.
    #[must_use]
    pub fn uv(self, s: f32, t: f32) -> [f32; 2] {
        let [u0, v0, u1, v1] = self.rect();
        [u0 + (u1 - u0) * s, v1 - (v1 - v0) * t]
    }
}

/// The bark map: ridged, cracked, patched; it tiles.
#[must_use]
pub fn bark(size: u32, seed: u64, look: &BarkLook) -> Maps {
    let n = size as usize;
    let dark = linear(look.dark);
    let light = linear(look.light);
    let patch = linear(look.patch);
    let mut height = vec![0.0f32; n * n];
    let mut albedo = Vec::with_capacity(n * n);
    let mut orm = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let u = x as f32 / n as f32;
            let v = y as f32 / n as f32;
            // Furrows run along the trunk (v): a lattice fine across it and
            // coarse along it, its columns wandering by a warp; then plates
            // a few times longer than wide, and fine fibre.
            let warp = fbm_tile2(mix(seed ^ 4), u, v, [4, 2], 3) * 0.12;
            let r = look.ridges;
            let furrow = tile2(seed, (u + warp) * r as f32, v * 2.0, [r, 2]) * 0.6
                + tile2(
                    mix(seed ^ 5),
                    (u + warp) * (r * 2) as f32,
                    v * 3.0,
                    [r * 2, 3],
                ) * 0.4;
            let ridge = 1.0 - furrow.abs().powf(0.6);
            let (f1, f2) = cells_tile2(mix(seed ^ 1), u + warp, v, [r, 1]);
            let crack = 1.0 - 0.6 * (1.0 - smoothstep(0.0, 0.05, f2 - f1));
            let fibre = tile2(mix(seed ^ 2), u * 96.0, v * 12.0, [96, 12]) * 0.5 + 0.5;
            let h = (0.75 * ridge + 0.25 * fibre) * crack;
            height[y * n + x] = h;
            let blotch = fbm_tile2(mix(seed ^ 3), u, v, [3, 3], 4) * 0.5 + 0.5;
            let mut c = mix3(dark, light, h.clamp(0.0, 1.0));
            c = mul3(c, 0.85 + 0.3 * blotch);
            let p = smoothstep(
                1.0 - look.patch_cover,
                1.0 - look.patch_cover + 0.12,
                blotch,
            ) * crack;
            c = mix3(c, patch, p * 0.9);
            albedo.push(srgb4(c, 255));
            orm.push([
                unit_byte(0.45 + 0.55 * crack * (0.4 + 0.6 * h)),
                unit_byte(look.roughness + 0.05 * (1.0 - h)),
                0,
                255,
            ]);
        }
    }
    Maps {
        size,
        albedo,
        normal: normals_from_height(size, &height, 6.0 * size as f32 / 256.0, true),
        orm,
    }
}

/// The rock map: noise, cracks, bands, bubbles and patches; it tiles.
#[must_use]
pub fn rock(size: u32, seed: u64, look: &RockLook) -> Maps {
    let n = size as usize;
    let dark = linear(look.dark);
    let light = linear(look.light);
    let cover = linear(look.cover);
    let mut height = vec![0.0f32; n * n];
    let mut albedo = Vec::with_capacity(n * n);
    let mut orm = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let u = x as f32 / n as f32;
            let v = y as f32 / n as f32;
            let base = (fbm_tile2(seed, u, v, [4, 4], 6) * 0.9 + 0.5).clamp(0.0, 1.0);
            let warp = fbm_tile2(mix(seed ^ 4), u, v, [3, 3], 3) * 0.6;
            let band = tile2(mix(seed ^ 5), 0.5, v * 14.0 + warp, [1, 14]) * 0.5 + 0.5;
            // Joints that come and go: a cell edge is a crack only where a
            // second noise says so, so the rock does not read as paving.
            let (f1, f2) = cells_tile2(mix(seed ^ 6), u + warp * 0.1, v, [4, 4]);
            let joint = fbm_tile2(mix(seed ^ 10), u, v, [5, 5], 3);
            let crack =
                1.0 - (1.0 - smoothstep(0.0, 0.025, f2 - f1)) * smoothstep(-0.1, 0.3, joint);
            let (b1, _) = cells_tile2(mix(seed ^ 7), u, v, [22, 22]);
            let bubble = 1.0 - smoothstep(0.12, 0.3, b1);
            let mut h = base * (1.0 - 0.45 * look.strata) + band * 0.45 * look.strata;
            h = h * (0.35 + 0.65 * crack) - bubble * 0.35 * look.vesicles;
            height[y * n + x] = h;
            let grain = tile2(mix(seed ^ 8), u * 128.0, v * 128.0, [128, 128]) * 0.5 + 0.5;
            let mut c = mix3(dark, light, (h * 1.2 - 0.1).clamp(0.0, 1.0));
            c = mul3(c, 0.88 + 0.24 * grain);
            let patches = fbm_tile2(mix(seed ^ 9), u, v, [3, 3], 5) * 0.5 + 0.5;
            let p = smoothstep(
                1.0 - look.cover_amount,
                1.0 - look.cover_amount + 0.15,
                patches,
            );
            c = mix3(c, cover, p * (0.6 + 0.4 * h));
            albedo.push(srgb4(c, 255));
            let cavity = (0.5 + h).clamp(0.0, 1.0)
                * (0.55 + 0.45 * crack)
                * (1.0 - 0.4 * bubble * look.vesicles);
            orm.push([
                unit_byte(0.35 + 0.65 * cavity),
                unit_byte(look.roughness + 0.08 * (1.0 - h) - 0.1 * p),
                0,
                255,
            ]);
        }
    }
    Maps {
        size,
        albedo,
        normal: normals_from_height(size, &height, 9.0 * size as f32 / 256.0, true),
        orm,
    }
}

/// A canvas the foliage cells are painted on, in texels.
struct Canvas {
    size: usize,
    colour: Vec<[f32; 3]>,
    alpha: Vec<f32>,
    height: Vec<f32>,
    rough: Vec<f32>,
}

impl Canvas {
    /// Paint a capsule from `a` to `b` (texels) of radius `ra` at `a` and
    /// `rb` at `b`, clipped to `clip` (`[x0, y0, x1, y1]`, texels).
    #[allow(clippy::too_many_arguments)]
    fn capsule(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        ra: f32,
        rb: f32,
        colour: [f32; 3],
        lift: f32,
        rough: f32,
        clip: [usize; 4],
    ) {
        let r = ra.max(rb) + 1.0;
        let x0 = ((a[0].min(b[0]) - r).floor().max(clip[0] as f32)) as usize;
        let y0 = ((a[1].min(b[1]) - r).floor().max(clip[1] as f32)) as usize;
        let x1 = ((a[0].max(b[0]) + r).ceil().min(clip[2] as f32 - 1.0)).max(0.0) as usize;
        let y1 = ((a[1].max(b[1]) + r).ceil().min(clip[3] as f32 - 1.0)).max(0.0) as usize;
        let d = [b[0] - a[0], b[1] - a[1]];
        let dd = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
                let t = ((p[0] * d[0] + p[1] * d[1]) / dd).clamp(0.0, 1.0);
                let q = [p[0] - d[0] * t, p[1] - d[1] * t];
                let dist = (q[0] * q[0] + q[1] * q[1]).sqrt();
                let radius = ra + (rb - ra) * t;
                let cover = (radius - dist + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let k = (dist / radius.max(0.5)).min(1.0);
                let dome = (1.0 - k * k).sqrt();
                self.paint(
                    x,
                    y,
                    cover,
                    colour,
                    lift + 0.5 * dome * radius.min(4.0) / 4.0,
                    rough,
                );
            }
        }
    }

    /// Paint a pointed leaf from `base` along `dir` (unit), `length` and
    /// half-width `width` (texels).
    #[allow(clippy::too_many_arguments)]
    fn leaf(
        &mut self,
        base: [f32; 2],
        dir: [f32; 2],
        length: f32,
        width: f32,
        colour: [f32; 3],
        vein: [f32; 3],
        lift: f32,
        rough: f32,
        clip: [usize; 4],
    ) {
        let r = length + width + 1.0;
        let x0 = ((base[0] - r).floor().max(clip[0] as f32)) as usize;
        let y0 = ((base[1] - r).floor().max(clip[1] as f32)) as usize;
        let x1 = ((base[0] + r).ceil().min(clip[2] as f32 - 1.0)).max(0.0) as usize;
        let y1 = ((base[1] + r).ceil().min(clip[3] as f32 - 1.0)).max(0.0) as usize;
        let side = [-dir[1], dir[0]];
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = [x as f32 + 0.5 - base[0], y as f32 + 0.5 - base[1]];
                let along = p[0] * dir[0] + p[1] * dir[1];
                let across = p[0] * side[0] + p[1] * side[1];
                if along < 0.0 || along > length {
                    continue;
                }
                let t = along / length;
                let half = width * (std::f32::consts::PI * t).sin().powf(0.8);
                let cover = (half - across.abs() + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let k = (across.abs() / half.max(0.5)).min(1.0);
                let rib = (1.0 - (across.abs() / 0.9).min(1.0)) * 0.6;
                let c = mix3(colour, vein, rib);
                let c = mul3(c, 0.85 + 0.15 * t);
                self.paint(
                    x,
                    y,
                    cover,
                    c,
                    lift + 0.6 * (1.0 - k * k) - 0.15 * rib,
                    rough,
                );
            }
        }
    }

    fn paint(&mut self, x: usize, y: usize, cover: f32, colour: [f32; 3], height: f32, rough: f32) {
        let i = y * self.size + x;
        self.colour[i] = mix3(self.colour[i], colour, cover);
        self.alpha[i] = self.alpha[i] + (1.0 - self.alpha[i]) * cover;
        if cover > 0.5 {
            self.height[i] = self.height[i].max(height);
            self.rough[i] = rough;
        }
    }
}

/// The foliage atlas: a leaf cluster, a needle spray, bare twigs and grass
/// blades, then the ground cover's dry grass, fern frond, weed leaf and
/// meadow flowers (item 11), one per [`FoliageCell`], over transparent
/// ground whose colour is spread from the shapes so a filtered edge does
/// not darken.
#[must_use]
pub fn foliage(size: u32, seed: u64, look: &FoliageLook) -> Maps {
    let n = size as usize;
    // A cell's side: D1's half of a 1024 atlas, a quarter of 2048's.
    let half = n / ATLAS_GRID as usize;
    let grid = ATLAS_GRID as usize;
    let mut canvas = Canvas {
        size: n,
        colour: vec![[0.0; 3]; n * n],
        alpha: vec![0.0; n * n],
        height: vec![0.0; n * n],
        rough: vec![look.roughness; n * n],
    };
    let cell = |c: FoliageCell| -> [usize; 4] {
        let k = c as usize;
        let x0 = (k % grid) * half;
        let y0 = (k / grid) * half;
        let pad = (half / 64).max(1);
        [x0 + pad, y0 + pad, x0 + half - pad, y0 + half - pad]
    };
    let s = half as f32;
    let twig = linear(look.twig);
    let frost = [0.85, 0.88, 0.92];
    let tint = |c: [f32; 3], t: f32| mix3(c, frost, look.frost * t * t);

    // Leaves: a forked twig and leaves along it, painted far to near.
    {
        let clip = cell(FoliageCell::Leaves);
        let mut r = Rng::new(mix(seed ^ 11));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let foot = [ox + 0.5 * s, oy + 0.97 * s];
        let mut stems = vec![(foot, [ox + 0.5 * s, oy + 0.15 * s])];
        for k in 0..4 {
            let at = 0.25 + 0.15 * k as f32;
            let from = [ox + 0.5 * s, oy + (0.97 - 0.82 * at) * s];
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            stems.push((
                from,
                [
                    from[0] + side * r.range(0.25, 0.4) * s,
                    from[1] - r.range(0.15, 0.3) * s,
                ],
            ));
        }
        for (a, b) in &stems {
            canvas.capsule(*a, *b, 0.012 * s, 0.005 * s, twig, 0.0, 0.8, clip);
        }
        let leaf = [linear(look.leaf[0]), linear(look.leaf[1])];
        for k in 0..look.leaves {
            let (a, b) = stems[r.below(stems.len() as u32) as usize];
            let t = r.range(0.15, 1.0);
            let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let angle = r.range(0.0, std::f32::consts::TAU);
            let dir = [angle.cos(), angle.sin()];
            let len = r.range(0.14, 0.22) * s;
            let colour = mix3(leaf[0], leaf[1], r.unit());
            let colour = tint(mul3(colour, r.range(0.8, 1.1)), r.unit());
            let vein = mul3(colour, 1.25);
            let lift = k as f32 / look.leaves as f32;
            canvas.leaf(
                at,
                dir,
                len,
                len * look.leaf_width * 0.5,
                colour,
                vein,
                lift,
                look.roughness,
                clip,
            );
        }
    }

    // Needles: a spray from the foot, needles either side of each stem.
    {
        let clip = cell(FoliageCell::Needles);
        let mut r = Rng::new(mix(seed ^ 12));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let needle = [linear(look.needle[0]), linear(look.needle[1])];
        let foot = [ox + 0.5 * s, oy + 0.98 * s];
        let tip = [ox + 0.5 * s, oy + 0.04 * s];
        let mut stems = vec![(foot, tip)];
        for k in 0..6 {
            let t = 0.2 + 0.12 * k as f32;
            let from = [foot[0], foot[1] + (tip[1] - foot[1]) * t];
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let reach = (1.0 - t) * 0.5 + 0.12;
            stems.push((
                from,
                [from[0] + side * reach * s, from[1] - reach * 0.6 * s],
            ));
        }
        for (si, (a, b)) in stems.iter().enumerate() {
            canvas.capsule(*a, *b, 0.01 * s, 0.004 * s, twig, 0.0, 0.8, clip);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = (dx * dx + dy * dy).sqrt();
            let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let count = (len / (0.012 * s)) as u32;
            for k in 0..count {
                let t = k as f32 / count.max(1) as f32;
                let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                for side in [-1.0f32, 1.0] {
                    let spread = r.range(0.7, 1.1);
                    let d = [
                        dir[0] * 0.6 - side * dir[1] * spread,
                        dir[1] * 0.6 + side * dir[0] * spread,
                    ];
                    let dl = (d[0] * d[0] + d[1] * d[1]).sqrt();
                    let nl =
                        r.range(0.07, 0.11) * s * (1.0 - 0.5 * t) * if si == 0 { 1.0 } else { 0.8 };
                    let end = [at[0] + d[0] / dl * nl, at[1] + d[1] / dl * nl];
                    let colour = mix3(needle[0], needle[1], r.unit());
                    let colour = tint(colour, 0.4 + 0.6 * t * r.unit());
                    canvas.capsule(
                        at,
                        end,
                        0.006 * s,
                        0.003 * s,
                        colour,
                        0.3 + 0.4 * r.unit(),
                        look.roughness,
                        clip,
                    );
                }
            }
        }
    }

    // Twigs: a bare, branching spray.
    {
        let clip = cell(FoliageCell::Twigs);
        let mut r = Rng::new(mix(seed ^ 13));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let mut stack = vec![(
            [ox + 0.5 * s, oy + 0.98 * s],
            -std::f32::consts::FRAC_PI_2,
            0.28 * s,
            0.026 * s,
            0u32,
        )];
        while let Some((at, angle, len, radius, depth)) = stack.pop() {
            let end = [at[0] + angle.cos() * len, at[1] + angle.sin() * len];
            let colour = tint(mul3(twig, r.range(0.85, 1.15)), depth as f32 / 6.0);
            canvas.capsule(
                at,
                end,
                radius,
                radius * 0.7,
                colour,
                depth as f32 * 0.1,
                0.85,
                clip,
            );
            if depth < 6 {
                for side in [-1.0f32, 1.0] {
                    let turn = side * r.range(0.25, 0.6);
                    stack.push((
                        end,
                        angle + turn,
                        len * r.range(0.6, 0.78),
                        radius * 0.7,
                        depth + 1,
                    ));
                }
            }
        }
    }

    // Grass: blades from the foot, bending as they rise.
    {
        let clip = cell(FoliageCell::Grass);
        let mut r = Rng::new(mix(seed ^ 14));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let foot = linear(look.grass[0]);
        let tip = linear(look.grass[1]);
        for k in 0..72 {
            let x = ox + r.range(0.08, 0.92) * s;
            let height = r.range(0.55, 0.95) * s;
            let bend = r.signed() * 0.25 * s;
            let width = r.range(0.016, 0.03) * s;
            let shade = r.range(0.8, 1.1);
            let lift = k as f32 / 72.0;
            let steps = 8;
            for j in 0..steps {
                let t0 = j as f32 / steps as f32;
                let t1 = (j + 1) as f32 / steps as f32;
                let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
                let colour = tint(mul3(mix3(foot, tip, t1), shade), t1);
                canvas.capsule(
                    p(t0),
                    p(t1),
                    width * (1.0 - t0) + 0.4,
                    width * (1.0 - t1) + 0.4,
                    colour,
                    lift,
                    look.roughness,
                    clip,
                );
            }
        }
    }

    // The ground cover's four cells (item 11, ADR 0201), each from its own
    // stream, so the four above are painted as they were.
    let unit2 = |d: [f32; 2]| {
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        [d[0] / l, d[1] / l]
    };

    // Dry grass: thinner, paler blades bending further than the green, two
    // in five ending in a seed head of grains either side of its last fifth.
    {
        let clip = cell(FoliageCell::DryGrass);
        let mut r = Rng::new(mix(seed ^ 15));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let foot = linear(look.dry[0]);
        let tip = linear(look.dry[1]);
        let straw = mix3(tip, [0.82, 0.74, 0.52], 0.35);
        let blades = 64;
        for k in 0..blades {
            let x = ox + r.range(0.1, 0.9) * s;
            let height = r.range(0.5, 0.94) * s;
            let bend = r.signed() * 0.32 * s;
            let width = r.range(0.012, 0.024) * s;
            let shade = r.range(0.78, 1.12);
            let headed = r.unit() < 0.4;
            let lift = k as f32 / blades as f32;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            let steps = 8;
            for j in 0..steps {
                let t0 = j as f32 / steps as f32;
                let t1 = (j + 1) as f32 / steps as f32;
                let colour = tint(mul3(mix3(foot, tip, t1), shade), t1);
                canvas.capsule(
                    p(t0),
                    p(t1),
                    width * (1.0 - t0) + 0.4,
                    width * (1.0 - t1) + 0.4,
                    colour,
                    lift,
                    look.roughness,
                    clip,
                );
            }
            if headed {
                let grains = 9;
                for g in 0..grains {
                    let t = 0.78 + 0.22 * g as f32 / grains as f32;
                    let at = p(t);
                    let side = if g % 2 == 0 { -1.0 } else { 1.0 };
                    let end = [at[0] + side * 0.02 * s, at[1] - 0.03 * s];
                    let colour = tint(mul3(straw, r.range(0.85, 1.1)), 1.0);
                    canvas.capsule(
                        at,
                        end,
                        0.011 * s,
                        0.006 * s,
                        colour,
                        lift + 0.2,
                        look.roughness,
                        clip,
                    );
                }
            }
        }
    }

    // A fern frond: a stalk from the foot to the tip, bowed a little, and
    // leaflets in pairs toward the tip, longest a third of the way up.
    {
        let clip = cell(FoliageCell::Frond);
        let mut r = Rng::new(mix(seed ^ 16));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let near = linear(look.frond[0]);
        let far = linear(look.frond[1]);
        let stalk = mul3(near, 0.7);
        let bow = r.signed() * 0.04 * s;
        let at = |t: f32| {
            [
                ox + 0.5 * s + bow * (std::f32::consts::PI * t).sin(),
                oy + (0.98 - 0.95 * t) * s,
            ]
        };
        let pieces = 8;
        for j in 0..pieces {
            let (t0, t1) = (j as f32 / pieces as f32, (j + 1) as f32 / pieces as f32);
            canvas.capsule(
                at(t0),
                at(t1),
                0.009 * s * (1.0 - 0.6 * t0),
                0.009 * s * (1.0 - 0.6 * t1),
                stalk,
                0.0,
                look.roughness,
                clip,
            );
        }
        let pairs = 22;
        for k in 0..pairs {
            let t = 0.08 + 0.9 * k as f32 / pairs as f32;
            let base = at(t);
            let reach = 0.42 * (1.0 - t).powf(0.8) * (t / 0.3).min(1.0).sqrt() * s;
            for side in [-1.0f32, 1.0] {
                let toward_tip = r.range(0.35, 0.6);
                let dir = unit2([side * (1.0 - toward_tip), -toward_tip]);
                let colour = tint(mul3(mix3(near, far, t), r.range(0.85, 1.1)), t);
                canvas.leaf(
                    base,
                    dir,
                    reach.max(0.02 * s),
                    reach.max(0.02 * s) * 0.17,
                    colour,
                    mul3(colour, 1.2),
                    k as f32 / pairs as f32,
                    look.roughness,
                    clip,
                );
            }
        }
    }

    // A broad weed leaf: a short stalk, one wide leaf, its midrib (the
    // leaf's own) and paired side veins.
    {
        let clip = cell(FoliageCell::Weed);
        let mut r = Rng::new(mix(seed ^ 17));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let dark = linear(look.weed[0]);
        let light = linear(look.weed[1]);
        let foot = [ox + 0.5 * s, oy + 0.98 * s];
        let base = [ox + 0.5 * s, oy + 0.86 * s];
        canvas.capsule(
            foot,
            base,
            0.014 * s,
            0.012 * s,
            mul3(dark, 0.8),
            0.0,
            0.8,
            clip,
        );
        let length = 0.82 * s;
        let width = 0.3 * s;
        let colour = mix3(dark, light, r.range(0.3, 0.6));
        let vein = mix3(light, [0.6, 0.66, 0.42], 0.3);
        canvas.leaf(
            base,
            [0.0, -1.0],
            length,
            width,
            colour,
            vein,
            0.2,
            look.roughness,
            clip,
        );
        for k in 0..7 {
            let t = 0.14 + 0.11 * k as f32;
            let from = [base[0], base[1] - length * t];
            let half = width * (std::f32::consts::PI * t).sin().powf(0.8) * 0.8;
            for side in [-1.0f32, 1.0] {
                let to = [from[0] + side * half, from[1] - 0.09 * s];
                canvas.capsule(
                    from,
                    to,
                    0.005 * s,
                    0.002 * s,
                    mix3(colour, vein, 0.6),
                    0.5,
                    look.roughness,
                    clip,
                );
            }
        }
    }

    // Meadow flowers: stems from the foot, a leaf or two on each, and a
    // head of petals round a darker eye, in one of three colours.
    {
        let clip = cell(FoliageCell::Bloom);
        let mut r = Rng::new(mix(seed ^ 18));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let stem = linear(look.grass[0]);
        let leafy = linear(look.weed[1]);
        let petals = look.bloom.map(linear);
        let stems = 7;
        for k in 0..stems {
            let x = ox + r.range(0.2, 0.8) * s;
            let height = r.range(0.5, 0.9) * s;
            let bend = r.signed() * 0.12 * s;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            let lift = k as f32 / stems as f32;
            for j in 0..6 {
                let (t0, t1) = (j as f32 / 6.0, (j + 1) as f32 / 6.0);
                canvas.capsule(
                    p(t0),
                    p(t1),
                    0.007 * s,
                    0.005 * s,
                    stem,
                    lift,
                    look.roughness,
                    clip,
                );
            }
            for _ in 0..2 {
                let t = r.range(0.15, 0.55);
                let side = if r.unit() < 0.5 { -1.0 } else { 1.0 };
                let dir = unit2([side, -r.range(0.6, 1.2)]);
                let len = r.range(0.08, 0.14) * s;
                canvas.leaf(
                    p(t),
                    dir,
                    len,
                    len * 0.22,
                    leafy,
                    mul3(leafy, 1.2),
                    lift,
                    look.roughness,
                    clip,
                );
            }
            let head = p(1.0);
            let colour = petals[r.below(3) as usize];
            let size = r.range(0.045, 0.07) * s;
            let count = 7;
            let turn = r.range(0.0, std::f32::consts::TAU);
            for q in 0..count {
                let a = turn + std::f32::consts::TAU * q as f32 / count as f32;
                canvas.leaf(
                    head,
                    [a.cos(), a.sin()],
                    size,
                    size * 0.38,
                    tint(mul3(colour, r.range(0.9, 1.05)), 1.0),
                    mul3(colour, 1.05),
                    lift + 0.3,
                    look.roughness,
                    clip,
                );
            }
            let eye = mix3(colour, [0.45, 0.32, 0.05], 0.7);
            canvas.capsule(
                head,
                head,
                size * 0.3,
                size * 0.3,
                eye,
                lift + 0.5,
                0.8,
                clip,
            );
        }
    }

    if let Some(meadow) = &look.meadow {
        meadow_cells(&mut canvas, &cell, s, seed, meadow, look, &tint);
    }

    // Spread colour into the transparent texels, a ring at a time, so a
    // filtered or mipped edge takes the shape's colour and not black.
    let mut known: Vec<bool> = canvas.alpha.iter().map(|&a| a > 0.0).collect();
    for _ in 0..16 {
        let mut next = known.clone();
        for y in 0..n {
            for x in 0..n {
                let i = y * n + x;
                if known[i] {
                    continue;
                }
                let mut sum = [0.0f32; 3];
                let mut count = 0.0;
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx >= n as i64 || ny >= n as i64 {
                        continue;
                    }
                    let j = ny as usize * n + nx as usize;
                    if known[j] {
                        sum = [
                            sum[0] + canvas.colour[j][0],
                            sum[1] + canvas.colour[j][1],
                            sum[2] + canvas.colour[j][2],
                        ];
                        count += 1.0;
                    }
                }
                if count > 0.0 {
                    canvas.colour[i] = mul3(sum, 1.0 / count);
                    next[i] = true;
                }
            }
        }
        known = next;
    }

    let albedo = (0..n * n)
        .map(|i| {
            // Colour was painted over black at partial cover; undo that so the
            // edge texel keeps the shape's colour.
            let a = canvas.alpha[i];
            let c = if a > 0.0 && a < 1.0 {
                mul3(canvas.colour[i], 1.0 / a.max(0.25))
            } else {
                canvas.colour[i]
            };
            srgb4(c, unit_byte(a))
        })
        .collect();
    let max_height = canvas
        .height
        .iter()
        .copied()
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let orm = (0..n * n)
        .map(|i| {
            let h = canvas.height[i] / max_height;
            [
                unit_byte(0.55 + 0.45 * h),
                unit_byte(canvas.rough[i]),
                0,
                255,
            ]
        })
        .collect();
    Maps {
        size,
        albedo,
        normal: normals_from_height(size, &canvas.height, 3.0 * size as f32 / 512.0, false),
        orm,
    }
}

/// **The meadow's further eight cells** (ADR 0201 section 10), each from its
/// own stream: tall wispy blades going to straw, some plumed; grass stems
/// with nodding seed heads; broad curling orange-brown blades; a dock's
/// long leaf with a wavy margin and a red midrib; thistle and teasel stems
/// with spiny leaves; a bracken frond, a triangle of pinnae of leaflets;
/// flower spikes over a few leaves; a dense mass of small leaves, lit on top
/// and darker inside, for a bush's cards.
#[allow(clippy::too_many_lines)]
fn meadow_cells(
    canvas: &mut Canvas,
    cell: &dyn Fn(FoliageCell) -> [usize; 4],
    s: f32,
    seed: u64,
    m: &MeadowLook,
    look: &FoliageLook,
    tint: &dyn Fn([f32; 3], f32) -> [f32; 3],
) {
    let unit2 = |d: [f32; 2]| {
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        [d[0] / l, d[1] / l]
    };
    let rough = look.roughness;
    let straw = linear(m.straw);

    // Tall wispy blades: thin, bending far, green going to straw over their
    // last third, three in ten ending in a plume of fine hairs.
    {
        let clip = cell(FoliageCell::Wisps);
        let mut r = Rng::new(mix(seed ^ 19));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let foot = linear(m.wisp[0]);
        let tip = linear(m.wisp[1]);
        let blades = 44;
        for k in 0..blades {
            let x = ox + r.range(0.12, 0.88) * s;
            let height = r.range(0.6, 0.97) * s;
            let bend = r.signed() * 0.38 * s;
            let width = r.range(0.007, 0.013) * s;
            let shade = r.range(0.8, 1.12);
            let plume = r.unit() < 0.3;
            let lift = k as f32 / blades as f32;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            let steps = 10;
            for j in 0..steps {
                let t0 = j as f32 / steps as f32;
                let t1 = (j + 1) as f32 / steps as f32;
                let c = mix3(foot, tip, smoothstep(0.45, 1.0, t1));
                canvas.capsule(
                    p(t0),
                    p(t1),
                    width * (1.0 - 0.8 * t0) + 0.4,
                    width * (1.0 - 0.8 * t1) + 0.4,
                    tint(mul3(c, shade), t1),
                    lift,
                    rough,
                    clip,
                );
            }
            if plume {
                for g in 0..12 {
                    let t = 0.8 + 0.2 * g as f32 / 12.0;
                    let at = p(t);
                    let side = if g % 2 == 0 { -1.0 } else { 1.0 };
                    let end = [
                        at[0] + side * r.range(0.015, 0.035) * s,
                        at[1] + r.range(-0.01, 0.02) * s,
                    ];
                    canvas.capsule(
                        at,
                        end,
                        0.004 * s + 0.3,
                        0.002 * s + 0.3,
                        tint(mul3(straw, r.range(0.9, 1.1)), 1.0),
                        lift + 0.1,
                        rough,
                        clip,
                    );
                }
            }
        }
    }

    // Seed-headed grass: a few low leaf blades, then stems each nodding
    // under a head of grains hung on short stalks, longest lowest.
    {
        let clip = cell(FoliageCell::Panicle);
        let mut r = Rng::new(mix(seed ^ 20));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let leaf = linear(m.wisp[0]);
        let stem = mix3(leaf, straw, 0.45);
        for k in 0..14 {
            let x = ox + r.range(0.2, 0.8) * s;
            let height = r.range(0.2, 0.45) * s;
            let bend = r.signed() * 0.25 * s;
            let width = r.range(0.012, 0.02) * s;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            for j in 0..6 {
                let (t0, t1) = (j as f32 / 6.0, (j + 1) as f32 / 6.0);
                canvas.capsule(
                    p(t0),
                    p(t1),
                    width * (1.0 - t0) + 0.4,
                    width * (1.0 - t1) + 0.4,
                    tint(mul3(leaf, r.range(0.85, 1.1)), t1),
                    k as f32 / 14.0 * 0.3,
                    rough,
                    clip,
                );
            }
        }
        let stems = 10;
        for k in 0..stems {
            let x = ox + r.range(0.18, 0.82) * s;
            let height = r.range(0.62, 0.95) * s;
            let bend = r.signed() * 0.2 * s;
            let lift = 0.3 + 0.7 * k as f32 / stems as f32;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            for j in 0..8 {
                let (t0, t1) = (j as f32 / 8.0, (j + 1) as f32 / 8.0);
                canvas.capsule(
                    p(t0),
                    p(t1),
                    0.006 * s + 0.4,
                    0.004 * s + 0.4,
                    tint(stem, t1),
                    lift,
                    rough,
                    clip,
                );
            }
            let spikelets = 14;
            for g in 0..spikelets {
                let t = 0.65 + 0.35 * g as f32 / spikelets as f32;
                let at = p(t);
                let side = if g % 2 == 0 { -1.0 } else { 1.0 };
                let reach = (1.0 - t) * 0.25 + 0.03;
                let end = [at[0] + side * reach * s, at[1] + 0.25 * reach * s];
                canvas.capsule(
                    at,
                    end,
                    0.003 * s + 0.3,
                    0.002 * s + 0.3,
                    tint(stem, 1.0),
                    lift,
                    rough,
                    clip,
                );
                let grain = [end[0] + side * 0.01 * s, end[1] + 0.035 * s];
                canvas.capsule(
                    end,
                    grain,
                    0.012 * s,
                    0.006 * s,
                    tint(mul3(straw, r.range(0.85, 1.1)), 1.0),
                    lift + 0.1,
                    rough,
                    clip,
                );
            }
        }
    }

    // Orange-brown blades: broader than the dry grass's, curling over at
    // their tips, many shades.
    {
        let clip = cell(FoliageCell::Rust);
        let mut r = Rng::new(mix(seed ^ 21));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let foot = linear(m.rust[0]);
        let tip = linear(m.rust[1]);
        let blades = 50;
        for k in 0..blades {
            let x = ox + r.range(0.1, 0.9) * s;
            let height = r.range(0.4, 0.9) * s;
            let bend = r.signed() * 0.42 * s;
            let curl = r.signed() * 0.12 * s;
            let width = r.range(0.02, 0.034) * s;
            let shade = r.range(0.75, 1.15);
            let lift = k as f32 / blades as f32;
            let p = |t: f32| {
                [
                    x + bend * t * t + curl * t * t * t * t,
                    oy + 0.99 * s - height * t,
                ]
            };
            let steps = 8;
            for j in 0..steps {
                let t0 = j as f32 / steps as f32;
                let t1 = (j + 1) as f32 / steps as f32;
                canvas.capsule(
                    p(t0),
                    p(t1),
                    width * (1.0 - 0.85 * t0) + 0.4,
                    width * (1.0 - 0.85 * t1) + 0.4,
                    tint(mul3(mix3(foot, tip, t1), shade), t1),
                    lift,
                    rough,
                    clip,
                );
            }
        }
    }

    // A dock leaf: a red stalk, one long lance leaf with a wavy margin, its
    // red midrib and paired side veins.
    {
        let clip = cell(FoliageCell::Dock);
        let mut r = Rng::new(mix(seed ^ 22));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let green = linear(m.dock[0]);
        let red = linear(m.dock[1]);
        let foot = [ox + 0.5 * s, oy + 0.98 * s];
        let base = [ox + 0.5 * s, oy + 0.84 * s];
        canvas.capsule(foot, base, 0.016 * s, 0.013 * s, red, 0.0, 0.8, clip);
        let length = 0.8 * s;
        let width = 0.19 * s;
        let colour = mul3(green, r.range(0.95, 1.15));
        let vein = mix3(colour, red, 0.35);
        canvas.leaf(
            base,
            [0.0, -1.0],
            length,
            width,
            colour,
            mul3(colour, 1.15),
            0.2,
            rough,
            clip,
        );
        for k in 0..12 {
            let t = 0.1 + 0.068 * k as f32;
            let half = width * (std::f32::consts::PI * t).sin().powf(0.8);
            for side in [-1.0f32, 1.0] {
                let c = [base[0] + side * half * 0.9, base[1] - length * t];
                canvas.capsule(
                    c,
                    c,
                    0.022 * s,
                    0.022 * s,
                    mul3(colour, r.range(0.9, 1.05)),
                    0.25,
                    rough,
                    clip,
                );
            }
        }
        let tip = [base[0], base[1] - length * 0.92];
        canvas.capsule(base, tip, 0.008 * s, 0.002 * s, red, 0.6, rough, clip);
        for k in 0..8 {
            let t = 0.12 + 0.1 * k as f32;
            let from = [base[0], base[1] - length * t];
            let half = width * (std::f32::consts::PI * t).sin().powf(0.8) * 0.8;
            for side in [-1.0f32, 1.0] {
                let to = [from[0] + side * half, from[1] - 0.07 * s];
                canvas.capsule(from, to, 0.004 * s, 0.002 * s, vein, 0.5, rough, clip);
            }
        }
    }

    // Thistles and teasels: stems with spiny leaves in pairs, a thistle's
    // green bulb under a purple tuft, or a teasel's spiny brown egg.
    {
        let clip = cell(FoliageCell::Thistle);
        let mut r = Rng::new(mix(seed ^ 23));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let leaf = linear(m.thistle[0]);
        let purple = linear(m.thistle[1]);
        let brown = linear(m.thistle[2]);
        let stems = 4;
        for k in 0..stems {
            let x = ox + (0.22 + 0.56 * (k as f32 + r.range(0.2, 0.8)) / stems as f32) * s;
            let height = r.range(0.6, 0.84) * s;
            let bend = r.signed() * 0.08 * s;
            let lift = k as f32 / stems as f32;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            for j in 0..8 {
                let (t0, t1) = (j as f32 / 8.0, (j + 1) as f32 / 8.0);
                canvas.capsule(
                    p(t0),
                    p(t1),
                    0.012 * s * (1.0 - 0.35 * t0),
                    0.012 * s * (1.0 - 0.35 * t1),
                    mul3(leaf, 0.85),
                    lift,
                    rough,
                    clip,
                );
            }
            for j in 0..3 {
                let t = 0.12 + 0.18 * j as f32;
                for side in [-1.0f32, 1.0] {
                    let dir = unit2([side, -r.range(0.3, 0.8)]);
                    let len = (0.2 - 0.04 * j as f32) * s;
                    let at = p(t);
                    let colour = mul3(leaf, r.range(0.85, 1.1));
                    canvas.leaf(
                        at,
                        dir,
                        len,
                        len * 0.22,
                        colour,
                        mul3(colour, 1.2),
                        lift,
                        rough,
                        clip,
                    );
                    for q in 1..4 {
                        let tt = q as f32 / 4.0;
                        let pt = [at[0] + dir[0] * len * tt, at[1] + dir[1] * len * tt];
                        for sd in [-1.0f32, 1.0] {
                            let perp = [-dir[1] * sd, dir[0] * sd];
                            let out = 0.035 * s * (std::f32::consts::PI * tt).sin();
                            let end = [
                                pt[0] + perp[0] * out + dir[0] * 0.01 * s,
                                pt[1] + perp[1] * out + dir[1] * 0.01 * s,
                            ];
                            canvas.capsule(
                                pt,
                                end,
                                0.004 * s + 0.3,
                                0.0015 * s + 0.3,
                                colour,
                                lift,
                                rough,
                                clip,
                            );
                        }
                    }
                }
            }
            let head = p(1.0);
            if r.unit() < 0.55 {
                let bulb = [head[0], head[1] + 0.04 * s];
                canvas.capsule(
                    bulb,
                    head,
                    0.045 * s,
                    0.04 * s,
                    mul3(leaf, 0.9),
                    lift + 0.2,
                    rough,
                    clip,
                );
                for q in 0..16 {
                    let a = -std::f32::consts::FRAC_PI_2 + (q as f32 / 15.0 - 0.5) * 1.8;
                    let len = r.range(0.05, 0.075) * s;
                    let end = [head[0] + a.cos() * len, head[1] + a.sin() * len];
                    canvas.capsule(
                        head,
                        end,
                        0.008 * s,
                        0.004 * s,
                        mul3(purple, r.range(0.85, 1.1)),
                        lift + 0.3,
                        rough,
                        clip,
                    );
                }
            } else {
                let low = [head[0], head[1] + 0.05 * s];
                let high = [head[0], head[1] - 0.05 * s];
                canvas.capsule(
                    low,
                    high,
                    0.04 * s,
                    0.03 * s,
                    brown,
                    lift + 0.2,
                    rough,
                    clip,
                );
                for q in 0..12 {
                    let a = q as f32 / 12.0 * std::f32::consts::TAU;
                    let c = [head[0], head[1] + 0.05 * s * a.sin() * 0.5];
                    let end = [c[0] + a.cos() * 0.055 * s, c[1] + a.sin() * 0.06 * s];
                    canvas.capsule(
                        c,
                        end,
                        0.004 * s + 0.3,
                        0.0015 * s + 0.3,
                        mul3(brown, 0.85),
                        lift + 0.25,
                        rough,
                        clip,
                    );
                }
                for side in [-1.0f32, 1.0] {
                    let end = [low[0] + side * 0.09 * s, low[1] - 0.1 * s];
                    canvas.capsule(
                        low,
                        end,
                        0.005 * s,
                        0.002 * s,
                        mul3(brown, 0.9),
                        lift + 0.2,
                        rough,
                        clip,
                    );
                }
            }
        }
    }

    // A bracken frond: a stalk bowed a little, pinnae in pairs, longest at
    // the foot (a triangle), each a row of leaflets either side.
    {
        let clip = cell(FoliageCell::Bracken);
        let mut r = Rng::new(mix(seed ^ 24));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let near = linear(m.bracken[0]);
        let far = linear(m.bracken[1]);
        let stalk = mul3(near, 0.65);
        let bow = r.signed() * 0.04 * s;
        let at = |t: f32| {
            [
                ox + 0.5 * s + bow * (std::f32::consts::PI * t).sin(),
                oy + (0.98 - 0.95 * t) * s,
            ]
        };
        for j in 0..8 {
            let (t0, t1) = (j as f32 / 8.0, (j + 1) as f32 / 8.0);
            canvas.capsule(
                at(t0),
                at(t1),
                0.011 * s * (1.0 - 0.6 * t0),
                0.011 * s * (1.0 - 0.6 * t1),
                stalk,
                0.0,
                rough,
                clip,
            );
        }
        let pairs = 14;
        for k in 0..pairs {
            let t = 0.1 + 0.85 * k as f32 / pairs as f32;
            let base = at(t);
            let reach = 0.46 * (1.0 - t).powf(0.9) * s;
            for side in [-1.0f32, 1.0] {
                let dir = unit2([side * 0.8, -0.45]);
                let end = [base[0] + dir[0] * reach, base[1] + dir[1] * reach];
                canvas.capsule(base, end, 0.004 * s, 0.002 * s, stalk, 0.1, rough, clip);
                let count = ((reach / (0.03 * s)) as u32).max(2);
                for q in 0..count {
                    let tt = (q as f32 + 0.5) / count as f32;
                    let pt = [base[0] + dir[0] * reach * tt, base[1] + dir[1] * reach * tt];
                    let ll = 0.05 * s * (1.0 - 0.6 * tt) * (0.4 + 0.6 * (1.0 - t));
                    for sd in [-1.0f32, 1.0] {
                        let perp = [-dir[1] * sd, dir[0] * sd];
                        let ldir = unit2([perp[0] + dir[0] * 0.6, perp[1] + dir[1] * 0.6]);
                        let colour = tint(mul3(mix3(near, far, t), r.range(0.85, 1.1)), t);
                        canvas.leaf(
                            pt,
                            ldir,
                            ll.max(0.012 * s),
                            ll.max(0.012 * s) * 0.35,
                            colour,
                            mul3(colour, 1.2),
                            0.2 + 0.8 * k as f32 / pairs as f32,
                            rough,
                            clip,
                        );
                    }
                }
            }
        }
    }

    // Flower spikes: lance leaves at the foot, stems each crowned with a
    // spike of florets narrowing to its tip, in one of three colours.
    {
        let clip = cell(FoliageCell::Spike);
        let mut r = Rng::new(mix(seed ^ 25));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let leaf = linear(look.weed[1]);
        let stem = linear(look.grass[0]);
        let colours = m.spike.map(linear);
        let foot = [ox + 0.5 * s, oy + 0.98 * s];
        for _ in 0..8 {
            let dir = unit2([r.signed(), -r.range(0.6, 1.4)]);
            let len = r.range(0.18, 0.28) * s;
            let colour = mul3(leaf, r.range(0.8, 1.05));
            canvas.leaf(
                foot,
                dir,
                len,
                len * 0.2,
                colour,
                mul3(colour, 1.2),
                0.1,
                rough,
                clip,
            );
        }
        let stems = 5;
        for k in 0..stems {
            let x = ox + r.range(0.25, 0.75) * s;
            let height = r.range(0.6, 0.93) * s;
            let bend = r.signed() * 0.06 * s;
            let lift = 0.2 + 0.8 * k as f32 / stems as f32;
            let p = |t: f32| [x + bend * t * t, oy + 0.99 * s - height * t];
            for j in 0..6 {
                let (t0, t1) = (j as f32 / 6.0, (j + 1) as f32 / 6.0);
                canvas.capsule(p(t0), p(t1), 0.008 * s, 0.005 * s, stem, lift, rough, clip);
            }
            let colour = colours[r.below(3) as usize];
            let florets = 26;
            for q in 0..florets {
                let t = 0.5 + 0.5 * q as f32 / florets as f32;
                let w = 0.035 * s * (1.0 - (t - 0.5) * 1.6).max(0.2);
                let c = p(t);
                let at = [c[0] + r.signed() * w, c[1]];
                let radius = 0.016 * s * (1.15 - t * 0.6);
                canvas.capsule(
                    at,
                    at,
                    radius,
                    radius,
                    tint(mul3(colour, r.range(0.85, 1.1)), 1.0),
                    lift + 0.3,
                    rough,
                    clip,
                );
            }
        }
    }

    // A bush's leaf mass: twigs from the foot into a round, lobed mass of
    // small leaves, darker inside and below, lit on top and at its rim.
    {
        let clip = cell(FoliageCell::Leafmass);
        let mut r = Rng::new(mix(seed ^ 26));
        let (ox, oy) = (clip[0] as f32, clip[1] as f32);
        let dark = linear(m.bush[0]);
        let light = linear(m.bush[1]);
        let twig = linear(look.twig);
        let centre = [ox + 0.5 * s, oy + 0.55 * s];
        let radius = 0.36 * s;
        for _ in 0..5 {
            let to = [ox + r.range(0.25, 0.75) * s, oy + r.range(0.35, 0.6) * s];
            canvas.capsule(
                [ox + 0.5 * s, oy + 0.98 * s],
                to,
                0.012 * s,
                0.005 * s,
                twig,
                0.0,
                0.85,
                clip,
            );
        }
        let phase = r.range(0.0, std::f32::consts::TAU);
        let leaves = 480;
        for k in 0..leaves {
            let a = r.range(0.0, std::f32::consts::TAU);
            let d = r.unit().sqrt();
            let lobe = 1.0 + 0.12 * (5.0 * a + phase).sin() + 0.06 * (9.0 * a).sin();
            let at = [
                centre[0] + a.cos() * d * radius * lobe,
                centre[1] + a.sin() * d * radius * lobe,
            ];
            let angle = r.range(0.0, std::f32::consts::TAU);
            let len = r.range(0.05, 0.085) * s;
            let up = ((centre[1] - at[1]) / radius * 0.5 + 0.5).clamp(0.0, 1.0);
            let light_share = ((0.2 + 0.55 * up + 0.25 * d) * r.range(0.7, 1.1)).clamp(0.0, 1.0);
            let colour = tint(mix3(dark, light, light_share), up);
            canvas.leaf(
                at,
                [angle.cos(), angle.sin()],
                len,
                len * 0.32,
                colour,
                mul3(colour, 1.15),
                k as f32 / leaves as f32,
                rough,
                clip,
            );
        }
    }
}

/// **The succulents' map** ([`crate::succulent`], the desert city's
/// planters; ADR 0180 as amended): four columns across, one per
/// [`crate::succulent::Skin`], each read from one side of a leaf or rib
/// (`u`) and from its foot (`v` 0, the top row) to its tip or crown. A
/// blue-grey agave leaf (a pale foot, faint bud prints, brown margins with
/// teeth and a dark terminal spine); a sage aloe leaf (pale dashes, its
/// margins and its last third reddening to a rust tip); a golden barrel
/// (dark grooves, green ribs, yellow spines along each crest with cream
/// areoles, a woolly crown); a red-spined barrel (blue-green, red spines, a
/// reddish crown). Opaque; it tiles, as a rock map does, so its columns
/// keep a margin the props do not sample.
#[must_use]
pub fn succulent(size: u32, seed: u64) -> Maps {
    let n = size as usize;
    let mut albedo = Vec::with_capacity(n * n);
    let mut orm = Vec::with_capacity(n * n);
    let mut height = vec![0.0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let u = (x as f32 + 0.5) / n as f32;
            let v = (y as f32 + 0.5) / n as f32;
            let column = ((u * 4.0) as usize).min(3);
            // Across the span the props sample, 0 to 1.
            let across = ((u * 4.0 - column as f32 - 0.08) / 0.84).clamp(0.0, 1.0);
            let grain = (fbm_tile2(mix(seed ^ 1), u, v, [16, 16], 4) * 0.9 + 0.5).clamp(0.0, 1.0);
            let foot = smoothstep(0.2, 0.02, v);
            let (colour, h, rough, occlusion) = if column < 2 {
                // A leaf: `a` 0 at its midrib, 1 at its margins.
                let a = (across - 0.5).abs() * 2.0;
                let teeth = a > 0.82 && (v * 22.0).fract() < 0.18 && v < 0.9;
                let mut c;
                let mut h = 0.5 - 0.3 * a * a;
                if column == 0 {
                    c = mix3(linear([166, 192, 184]), linear([142, 168, 160]), a * a);
                    c = mul3(c, 0.92 + 0.16 * grain);
                    let band = smoothstep(
                        0.8,
                        1.0,
                        ((v * 26.0 + a * a * 1.5) * std::f32::consts::TAU).sin() * 0.5 + 0.5,
                    );
                    c = mix3(c, linear([192, 208, 200]), 0.3 * band * (1.0 - a));
                    c = mix3(c, linear([206, 210, 182]), foot);
                    c = mix3(c, linear([132, 104, 72]), 0.8 * smoothstep(0.86, 0.96, a));
                    if teeth {
                        c = linear([110, 70, 48]);
                        h += 0.2;
                    }
                    c = mix3(c, linear([80, 52, 38]), smoothstep(0.9, 0.96, v));
                } else {
                    c = mix3(linear([170, 182, 122]), linear([150, 162, 104]), a * a);
                    c = mul3(c, 0.92 + 0.16 * grain);
                    let (f1, _) = cells_tile2(mix(seed ^ 2), u, v, [48, 96]);
                    let spot = (1.0 - smoothstep(0.1, 0.2, f1)) * (1.0 - smoothstep(0.6, 0.75, v));
                    c = mix3(c, linear([216, 222, 190]), 0.6 * spot * (1.0 - a));
                    h += 0.15 * spot;
                    c = mix3(c, linear([198, 200, 152]), foot);
                    c = mix3(c, linear([200, 98, 64]), 0.9 * smoothstep(0.55, 0.95, v));
                    c = mix3(c, linear([184, 106, 72]), 0.7 * smoothstep(0.82, 0.95, a));
                    if teeth {
                        c = linear([172, 140, 92]);
                        h += 0.2;
                    }
                    c = mix3(c, linear([142, 60, 44]), smoothstep(0.94, 0.98, v));
                }
                let rough = if column == 0 { 0.5 } else { 0.6 };
                (c, h, rough, 0.82 + 0.18 * smoothstep(0.0, 0.3, v))
            } else {
                // A rib: 0 in its groove, 1 on its crest.
                let golden = column == 2;
                let (groove, rib, spine, crown) = if golden {
                    (
                        [62, 98, 52],
                        [118, 160, 78],
                        [238, 208, 112],
                        [228, 206, 142],
                    )
                } else {
                    (
                        [64, 96, 80],
                        [128, 162, 136],
                        [216, 112, 64],
                        [208, 138, 90],
                    )
                };
                let mut c = mix3(linear(groove), linear(rib), smoothstep(0.0, 0.55, across));
                c = mul3(c, 0.9 + 0.2 * grain);
                let streak = 0.75 + 0.25 * ((v * 54.0) * std::f32::consts::TAU).sin();
                c = mix3(
                    c,
                    linear(spine),
                    0.9 * smoothstep(0.62, 0.86, across) * streak,
                );
                let areole = across > 0.86 && ((v * 18.0).fract() - 0.5).abs() < 0.12;
                if areole {
                    c = linear(if golden {
                        [246, 234, 192]
                    } else {
                        [234, 210, 172]
                    });
                }
                c = mix3(c, linear(crown), 0.9 * smoothstep(0.86, 0.97, v));
                c = mix3(c, linear([120, 108, 72]), 0.6 * smoothstep(0.1, 0.0, v));
                let h = across * 0.6 + if areole { 0.2 } else { 0.0 };
                (c, h, 0.7, 0.8 + 0.2 * smoothstep(0.0, 0.6, across))
            };
            albedo.push(srgb4(colour, 255));
            orm.push([unit_byte(occlusion), unit_byte(rough), 0, 255]);
            height[y * n + x] = h;
        }
    }
    Maps {
        size,
        albedo,
        normal: normals_from_height(size, &height, 3.0 * size as f32 / 256.0, true),
        orm,
    }
}

/// **A map no mesh reads**, `size` texels on a side: grey, flat and
/// opaque, for a package slot its props leave empty (the succulents' bark
/// and foliage).
#[must_use]
pub fn flat(size: u32) -> Maps {
    let n = (size * size) as usize;
    Maps {
        size,
        albedo: vec![[128, 128, 128, 255]; n],
        normal: vec![[128, 128, 255, 255]; n],
        orm: vec![[255, 200, 0, 255]; n],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BARK: BarkLook = BarkLook {
        dark: [50, 40, 30],
        light: [120, 100, 80],
        ridges: 6,
        patch: [110, 120, 80],
        patch_cover: 0.3,
        roughness: 0.85,
    };

    #[test]
    fn the_tiling_maps_tile() {
        // A tiling map's first column continues its last: their difference is
        // no larger than a step inside the map.
        let m = bark(64, 3, &BARK);
        let n = 64usize;
        let luma = |p: [u8; 4]| i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2]);
        let mut across_seam = 0i32;
        let mut inside = 0i32;
        for y in 0..n {
            across_seam += (luma(m.albedo[y * n]) - luma(m.albedo[y * n + n - 1])).abs();
            inside += (luma(m.albedo[y * n + 1]) - luma(m.albedo[y * n])).abs();
        }
        assert!(
            across_seam < inside * 2 + 64,
            "the seam steps {across_seam} against {inside} inside"
        );
    }

    #[test]
    fn the_foliage_atlas_has_shapes_and_holes() {
        let look = FoliageLook {
            leaf: [[60, 90, 40], [90, 120, 50]],
            needle: [[30, 60, 40], [50, 80, 50]],
            twig: [70, 55, 40],
            grass: [[60, 80, 40], [140, 150, 80]],
            dry: [[120, 92, 48], [214, 170, 96]],
            frond: [[44, 84, 30], [92, 132, 46]],
            weed: [[40, 72, 30], [86, 120, 52]],
            bloom: [[236, 232, 214], [228, 196, 64], [150, 110, 180]],
            meadow: None,
            frost: 0.0,
            leaves: 40,
            leaf_width: 0.4,
            roughness: 0.7,
        };
        // Needles are under a texel wide in a cell below 128, so test at
        // that cell size: the eight painted cells hold shapes and holes, the
        // eight left clear without a meadow's look are clear, and with one
        // (ADR 0201 section 10) hold their shapes, the first eight painted
        // to the byte as without it.
        let census = |m: &Maps, cell: usize| {
            let (x0, y0) = ((cell % 4) * 128, (cell / 4) * 128);
            let mut solid = 0;
            let mut clear = 0;
            for y in y0..y0 + 128 {
                for x in x0..x0 + 128 {
                    match m.albedo[y * 512 + x][3] {
                        0 => clear += 1,
                        200.. => solid += 1,
                        _ => {}
                    }
                }
            }
            (solid, clear)
        };
        let m = foliage(512, 5, &look);
        for cell in 0..16usize {
            let (solid, clear) = census(&m, cell);
            if cell >= 8 {
                assert_eq!(solid, 0, "cell {cell} is left for the set pieces");
                continue;
            }
            assert!(solid > 800, "cell {cell} has {solid} solid texels");
            assert!(clear > 1600, "cell {cell} has {clear} clear texels");
        }
        let meadow = FoliageLook {
            meadow: Some(MeadowLook {
                wisp: [[70, 100, 40], [190, 180, 120]],
                straw: [214, 196, 140],
                rust: [[120, 60, 30], [200, 120, 60]],
                dock: [[40, 70, 30], [140, 50, 40]],
                thistle: [[90, 110, 80], [150, 80, 160], [120, 90, 60]],
                bracken: [[60, 100, 30], [130, 160, 60]],
                spike: [[150, 90, 190], [220, 120, 160], [236, 232, 220]],
                bush: [[30, 60, 26], [90, 130, 50]],
            }),
            ..look
        };
        let n = foliage(512, 5, &meadow);
        for cell in 0..16usize {
            let (solid, clear) = census(&n, cell);
            println!("cell {cell}: {solid} solid, {clear} clear");
            if cell < 8 {
                assert_eq!(census(&m, cell), (solid, clear), "cell {cell} moved");
                continue;
            }
            // The leaf mass fills most of its cell (a bush's card reads
            // solid); every other holds a shape with holes through it.
            assert!(solid > 800, "cell {cell} has {solid} solid texels");
            let holes = if cell == FoliageCell::Leafmass as usize {
                1200
            } else {
                1600
            };
            assert!(clear > holes, "cell {cell} has {clear} clear texels");
        }
    }
}
