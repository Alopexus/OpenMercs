//! A recipe made into maps: albedo, normal and ORM, square, at a chosen
//! resolution.
//!
//! **The maps follow the remade Mechs' convention** (ADR 0043, and
//! `tools/remake/bake.py` and `material.py`, which write them), so F4 and T4
//! can bind a remade texture the way `hardware/remade.rs` binds a Mech's:
//!
//! - `albedo`: sRGB colour; alpha the original's mask (255 when opaque);
//! - `normal`: tangent space, **+Y** (OpenGL, as Blender bakes and glTF
//!   expects), the image's V running down it, 8-bit, non-colour; a flat
//!   texel is `(128, 128, 255)`;
//! - `orm`: non-colour, glTF's packing: red occlusion, green roughness,
//!   blue metal; **alpha the scene light's hold on the texel**: 255 lit as
//!   any surface is, lower where the recipe's [`Emission`] draws it at
//!   `255 - alpha` of its full colour whatever the light (ADR 0047 decision
//!   11). A recipe with no emission writes 255, as before it existed.
//!
//! Each map is `size * size * 4` bytes, row-major from the top.
//!
//! **Deterministic**: the same recipe at the same size gives the same bytes
//! on any machine and with any number of threads. Every texel is a pure
//! function of its position (see [`crate::noise`]), threads only split the
//! rows, and every sum over the image runs in one fixed order.

use crate::alpha;
use crate::key::pixel_key;
use crate::noise::{self, Cells, lerp, saturate, smoothstep, unit};
use crate::recipe::{
    Alpha, Blades, Bond, CellsOutput, CellsPattern, Courses, Emission, Fbm, Hex, Layer, Mask, Mode,
    Pattern, Pebbles, Recipe, Ripples,
};
use crate::structure::{self, NO_PIECE, StructureMap};

/// The default resolution (the owner, 2026-10-02).
pub const DEFAULT_SIZE: u32 = 2048;
/// The lower tier, which a standalone headset will need.
pub const LOWER_SIZE: u32 = 1024;
/// The largest size: ADR 0043's ceiling on a remade map.
pub const MOST_SIZE: u32 = 4096;
/// The smallest size, for tests.
pub const LEAST_SIZE: u32 = 8;

/// The original image a recipe remakes, as the loader decodes it: needed
/// only when its alpha is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Original<'a> {
    pub width: u16,
    pub height: u16,
    /// Straight RGBA, row-major from the top: the key's own bytes.
    pub rgba: &'a [u8],
}

/// The three maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maps {
    pub size: u32,
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
}

/// Why a recipe could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenerateError {
    /// The size is outside [`LEAST_SIZE`] to [`MOST_SIZE`].
    Size(u32),
    /// The recipe's alpha is drawn, and no original was given.
    NeedsOriginal,
    /// The original given is not the image the recipe names.
    WrongOriginal,
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenerateError::Size(size) => {
                write!(f, "size {size} is outside {LEAST_SIZE} to {MOST_SIZE}")
            }
            GenerateError::NeedsOriginal => {
                f.write_str("the recipe keeps its original's alpha and no original was given")
            }
            GenerateError::WrongOriginal => {
                f.write_str("the original given does not have the recipe's key")
            }
        }
    }
}

impl std::error::Error for GenerateError {}

/// Make `recipe`'s maps at `size` by `size`, on as many threads as the
/// machine offers.
///
/// # Errors
///
/// See [`GenerateError`].
pub fn generate(
    recipe: &Recipe,
    size: u32,
    original: Option<Original>,
) -> Result<Maps, GenerateError> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    generate_on(recipe, size, original, threads)
}

/// [`generate`] on exactly `threads` threads: the bytes do not depend on it.
///
/// # Errors
///
/// See [`GenerateError`].
pub fn generate_on(
    recipe: &Recipe,
    size: u32,
    original: Option<Original>,
    threads: usize,
) -> Result<Maps, GenerateError> {
    if !(LEAST_SIZE..=MOST_SIZE).contains(&size) {
        return Err(GenerateError::Size(size));
    }
    // The original is needed for its alpha (unless the recipe draws its own
    // cutout) or for its structure.
    let original = if recipe.needs_original() {
        let original = original.ok_or(GenerateError::NeedsOriginal)?;
        let key = pixel_key(original.width, original.height, original.rgba)
            .map_err(|_| GenerateError::WrongOriginal)?;
        if key != recipe.texture_key() {
            return Err(GenerateError::WrongOriginal);
        }
        Some(original)
    } else {
        None
    };
    Ok(make(recipe, size, original, threads))
}

/// [`generate_on`] once the size and the original are checked: the tests
/// make a structured recipe from a stand-in original through it.
pub(crate) fn make(recipe: &Recipe, size: u32, original: Option<Original>, threads: usize) -> Maps {
    let cut = recipe.structure.as_ref().is_some_and(|s| s.cut);
    let mask = match (recipe.alpha, original, &recipe.cutout) {
        (Alpha::Keyed | Alpha::Graded, _, Some(cutout)) => {
            Some(cut_out(cutout, size as usize, recipe.seed))
        }
        (Alpha::Keyed | Alpha::Graded, Some(original), None) => Some(alpha::upscale(
            original.width,
            original.height,
            original.rgba,
            recipe.alpha == Alpha::Keyed || cut,
            recipe.tiles,
            size,
        )),
        _ => None,
    };
    let traced = match (&recipe.structure, original) {
        (Some(structure), Some(original)) => Some(structure::trace(
            structure,
            &original,
            recipe.alpha != Alpha::Opaque,
            recipe.tiles,
            size,
        )),
        _ => None,
    };
    let n = size as usize;
    let fields = Fields::sample(recipe, n, threads.max(1), traced.as_ref());
    let mut maps = finish(recipe, n, fields, mask.as_deref());
    if let (Some(windows), Some(traced), Some(structure)) =
        (&recipe.windows, &traced, &recipe.structure)
    {
        let bits = structure
            .regions
            .iter()
            .enumerate()
            .filter(|(_, region)| windows.regions.contains(&region.name))
            .fold(0u64, |bits, (i, _)| bits | (1 << i));
        let mut selected = lit_pieces(recipe.seed, 0x77696e, windows.lit, bits, &traced.pieces);
        // A strict subset: a one-pane repeating image remains unlit. No
        // seed, resolution or cache reload can turn an entire facade on.
        let candidates: Vec<_> = traced
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, region)| bits & (1 << **region) != 0)
            .map(|(i, _)| i)
            .collect();
        if windows.lit < 1.0 && candidates.iter().all(|&i| selected[i]) {
            if let Some(&i) = candidates.last() {
                selected[i] = false;
            }
        }
        for (i, &region) in traced.region.iter().enumerate() {
            if region < 64 && bits & (1u64 << region) != 0 {
                // Keep lamp ORM alpha untouched. A three-state glass mask
                // cannot create selected windows by filtering wall/unlit glass.
                maps.normal[4 * i + 3] = if selected
                    .get(traced.piece[i] as usize)
                    .copied()
                    .unwrap_or(false)
                {
                    0
                } else {
                    128
                };
            }
        }
    }
    maps
}

/// **A redrawn decal's mask** ([`crate::recipe::Cutout`]): at each texel's
/// centre the paint's value less the clear's, as a byte. A shape's soft
/// edge gives the outline its antialiased ramp.
fn cut_out(cutout: &crate::recipe::Cutout, n: usize, seed: u32) -> Vec<u8> {
    let mut mask = Vec::with_capacity(n * n);
    let scale = 1.0 / n as f32;
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let paint = saturate(evaluate(&cutout.paint, u, v, seed).value);
            let clear = cutout.clear.as_ref().map_or(0.0, |clear| {
                saturate(evaluate(clear, u, v, noise::salt(seed, 0x6375_7421)).value)
            });
            mask.push(byte(paint * (1.0 - clear)));
        }
    }
    mask
}

/// What the layers lay down at every texel, before post-processing.
struct Fields {
    height: Vec<f32>,
    colour: Vec<[f32; 3]>,
    roughness: Vec<f32>,
    metal: Vec<f32>,
    /// The level the texel is drawn at whatever the scene's light, `[0, 1]`.
    emission: Vec<f32>,
}

/// One texel's state while the layers are laid.
#[derive(Debug, Clone, Copy)]
struct Texel {
    height: f32,
    colour: [f32; 3],
    roughness: f32,
    metal: f32,
    /// The distance to the edge of the texel's structure region, in tiles
    /// (0 without a structure).
    border: f32,
    emission: f32,
}

/// One texel of a structure map, as the layers read it.
#[derive(Debug, Clone, Copy)]
struct Traced {
    region: u8,
    height: f32,
    border: f32,
    shade: f32,
    piece: u32,
}

/// A pattern's reading at a point: `value` in `[0, 1]` and `tone`, which
/// picks a colour from the ramp.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    value: f32,
    tone: f32,
}

impl Fields {
    fn sample(recipe: &Recipe, n: usize, threads: usize, traced: Option<&StructureMap>) -> Fields {
        let mut height = vec![0.0; n * n];
        let mut colour = vec![[0.0; 3]; n * n];
        let mut roughness = vec![0.0; n * n];
        let mut metal = vec![0.0; n * n];
        let mut emission = vec![0.0; n * n];
        let bits: Vec<u64> = recipe
            .layers
            .iter()
            .map(|layer| recipe.region_bits(layer))
            .collect();
        let lights = Lights::of(recipe, traced);
        let (bits, lights) = (bits.as_slice(), &lights);
        let rows_each = n.div_ceil(threads);
        std::thread::scope(|scope| {
            for (band, ((((h, c), r), m), e)) in height
                .chunks_mut(rows_each * n)
                .zip(colour.chunks_mut(rows_each * n))
                .zip(roughness.chunks_mut(rows_each * n))
                .zip(metal.chunks_mut(rows_each * n))
                .zip(emission.chunks_mut(rows_each * n))
                .enumerate()
            {
                scope.spawn(move || {
                    for (i, ((((h, c), r), m), e)) in
                        h.iter_mut().zip(c).zip(r).zip(m).zip(e).enumerate()
                    {
                        let index = band * rows_each * n + i;
                        let u = ((index % n) as f32 + 0.5) / n as f32;
                        let v = ((index / n) as f32 + 0.5) / n as f32;
                        let at = traced.map(|map| Traced {
                            region: map.region[index],
                            height: map.height[index],
                            border: map.border[index],
                            shade: map.shade[index],
                            piece: map.piece[index],
                        });
                        let texel = texel(recipe, bits, lights, u, v, at);
                        *h = texel.height;
                        *c = texel.colour;
                        *r = texel.roughness;
                        *m = texel.metal;
                        *e = texel.emission;
                    }
                });
            }
        });
        Fields {
            height,
            colour,
            roughness,
            metal,
            emission,
        }
    }
}

/// **The recipe's emission sources, ready to lay**: each one's regions as a
/// set of bits, and, where it lights a share of its regions' pieces, which
/// pieces are lit.
struct Lights {
    bits: Vec<u64>,
    lit: Vec<Option<Vec<bool>>>,
}

impl Lights {
    fn of(recipe: &Recipe, traced: Option<&StructureMap>) -> Lights {
        let bits: Vec<u64> = recipe
            .emission
            .iter()
            .map(|emission| recipe.emission_bits(emission))
            .collect();
        let lit = recipe
            .emission
            .iter()
            .zip(&bits)
            .enumerate()
            .map(|(index, (emission, &bits))| {
                let share = emission.lit?;
                let map = traced?;
                Some(lit_pieces(
                    recipe.seed,
                    index as u32,
                    share,
                    bits,
                    &map.pieces,
                ))
            })
            .collect();
        Lights { bits, lit }
    }
}

/// **Which pieces of the regions in `bits` are lit**: `share` of them,
/// rounded, and at least one when the share is above nothing, chosen by
/// ranking each piece by a hash of the recipe's seed, the source and the
/// piece's number. The pieces are numbered from the original's texels, so
/// the same windows are lit at every size.
fn lit_pieces(seed: u32, source: u32, share: f32, bits: u64, pieces: &[u8]) -> Vec<bool> {
    let salt = noise::salt(seed, 0x6c69_7400 ^ source);
    let mut candidates: Vec<(u32, usize)> = pieces
        .iter()
        .enumerate()
        .filter(|(_, region)| bits & (1u64 << **region) != 0)
        .map(|(piece, _)| (noise::mix(salt ^ noise::mix(piece as u32)), piece))
        .collect();
    candidates.sort_unstable();
    let count = candidates.len();
    let mut wanted = (share * count as f32 + 0.5).floor() as usize;
    if share > 0.0 && count > 0 {
        wanted = wanted.max(1);
    }
    let mut lit = vec![false; pieces.len()];
    for (_, piece) in candidates.into_iter().take(wanted.min(count)) {
        lit[piece] = true;
    }
    lit
}

/// The seed of layer `index` (the base is 0), or of the shared seed a layer
/// names; a mask's is derived from its layer's.
fn layer_seed(recipe: &Recipe, index: u32, shared: Option<u32>) -> u32 {
    match shared {
        Some(shared) => noise::salt(recipe.seed, 0x5eed_0000 ^ shared),
        None => noise::salt(recipe.seed, index),
    }
}

/// One texel: the base, then the structure region's paint, height and
/// finish, then the layers laid in it, then the lights (their colour and
/// their level), then the original's shading where the region keeps it.
fn texel(
    recipe: &Recipe,
    bits: &[u64],
    lights: &Lights,
    u: f32,
    v: f32,
    at: Option<Traced>,
) -> Texel {
    let base = evaluate(&recipe.base.pattern, u, v, layer_seed(recipe, 0, None));
    let mut texel = Texel {
        height: base.value * recipe.base.height,
        colour: ramp(&recipe.base.colours, base.tone),
        roughness: recipe.base.roughness,
        metal: recipe.base.metal,
        border: 0.0,
        emission: 0.0,
    };
    let region = at.and_then(|at| {
        let region = recipe
            .structure
            .as_ref()?
            .regions
            .get(usize::from(at.region))?;
        Some((at, region))
    });
    if let Some((at, region)) = region {
        texel.height += at.height;
        texel.border = at.border;
        if let Some(paint) = region.paint {
            texel.colour = paint.floats();
        }
        if let Some(roughness) = region.roughness {
            texel.roughness = roughness;
        }
        if let Some(metal) = region.metal {
            texel.metal = metal;
        }
    }
    let inside = at.map_or(u64::MAX, |at| 1u64 << at.region);
    for (index, layer) in recipe.layers.iter().enumerate() {
        if bits.get(index).is_some_and(|bits| bits & inside == 0) {
            continue;
        }
        let seed = layer_seed(recipe, index as u32 + 1, layer.seed);
        lay(layer, u, v, seed, &mut texel);
    }
    for (index, emission) in recipe.emission.iter().enumerate() {
        if lights
            .bits
            .get(index)
            .is_some_and(|bits| bits & inside == 0)
        {
            continue;
        }
        if let Some(lit) = lights.lit.get(index).and_then(Option::as_ref) {
            let piece = at.map_or(NO_PIECE, |at| at.piece);
            if !lit.get(piece as usize).copied().unwrap_or(false) {
                continue;
            }
        }
        let seed = noise::salt(recipe.seed, 0x656d_0000 ^ index as u32);
        shine(emission, u, v, seed, &mut texel);
    }
    if let Some((at, region)) = region
        && region.shade > 0.0
    {
        let shade = lerp(1.0, at.shade.clamp(0.0, 4.0), region.shade);
        for c in &mut texel.colour {
            *c = saturate(*c * shade);
        }
    }
    texel
}

fn lay(layer: &Layer, u: f32, v: f32, seed: u32, texel: &mut Texel) {
    let present = layer
        .mask
        .as_ref()
        .map_or(1.0, |mask| masked(mask, u, v, seed, texel));
    if present <= 0.0 {
        return;
    }
    let sample = evaluate(&layer.pattern, u, v, seed);
    let value = sample.value * present;
    if value <= 0.0 {
        return;
    }
    let (cover, height) = match layer.mode {
        Mode::Blend => (value, value * layer.height),
        // A stacked thing's own profile is its height; its outline is
        // antialiased over the lowest eighth of it.
        Mode::Stack => (
            smoothstep(0.0, 0.125, sample.value) * present,
            value * layer.height,
        ),
        Mode::Carve => (value, -value * layer.height),
    };
    texel.height += height;
    let cover = cover * layer.opacity;
    if !layer.colours.is_empty() {
        let colour = ramp(&layer.colours, sample.tone);
        for (c, new) in texel.colour.iter_mut().zip(colour) {
            *c = lerp(*c, new, cover);
        }
    }
    if let Some(roughness) = layer.roughness {
        texel.roughness = lerp(texel.roughness, roughness, cover);
    }
    if let Some(metal) = layer.metal {
        texel.metal = lerp(texel.metal, metal, cover);
    }
}

/// One light laid on a texel it covers: its colour over the albedo by the
/// mask's coverage, and the texel's level raised to the light's strength by
/// the same coverage (the strongest light at a texel wins).
fn shine(emission: &Emission, u: f32, v: f32, seed: u32, texel: &mut Texel) {
    let cover = emission
        .mask
        .as_ref()
        .map_or(1.0, |mask| masked(mask, u, v, seed, texel));
    if cover <= 0.0 {
        return;
    }
    if let Some(colour) = emission.colour {
        for (c, new) in texel.colour.iter_mut().zip(colour.floats()) {
            *c = lerp(*c, new, cover);
        }
    }
    texel.emission = texel.emission.max(cover * emission.strength);
}

/// How much of a layer its mask lets through: a step over the mask's
/// pattern, the region border's distance or the height so far, times any
/// second mask's.
fn masked(mask: &Mask, u: f32, v: f32, seed: u32, texel: &Texel) -> f32 {
    let value = if mask.border {
        texel.border
    } else {
        mask.pattern.as_ref().map_or(texel.height, |pattern| {
            evaluate(pattern, u, v, noise::salt(seed, 0x6d61_736b)).value
        })
    };
    let present = smoothstep(mask.from, mask.to, value);
    match &mask.and {
        // The second mask draws its own randomness, so the two differ.
        Some(and) if present > 0.0 => present * masked(and, u, v, noise::salt(seed, 1), texel),
        _ => present,
    }
}

/// The colour `tone` picks from evenly spaced stops.
fn ramp(colours: &[Hex], tone: f32) -> [f32; 3] {
    match colours {
        [] => [0.5; 3],
        [only] => only.floats(),
        _ => {
            let position = saturate(tone) * (colours.len() - 1) as f32;
            let i = (position.floor() as usize).min(colours.len() - 2);
            let t = position - i as f32;
            let (a, b) = (colours[i].floats(), colours[i + 1].floats());
            [
                lerp(a[0], b[0], t),
                lerp(a[1], b[1], t),
                lerp(a[2], b[2], t),
            ]
        }
    }
}

fn evaluate(pattern: &Pattern, u: f32, v: f32, seed: u32) -> Sample {
    match pattern {
        Pattern::Flat { value } => Sample {
            value: *value,
            tone: 0.0,
        },
        Pattern::Fbm(fbm) => {
            let (u, v) = warped(fbm.warp, fbm.scale, u, v, seed);
            let n = noise::fbm(u, v, fbm.scale, fbm.octaves, fbm.gain, seed);
            let value = saturate(0.5 + 0.5 * n * fbm.contrast);
            Sample { value, tone: value }
        }
        Pattern::Ridged(fbm) => ridged(fbm, u, v, seed),
        Pattern::Cells(cells) => cellular(cells, u, v, seed),
        Pattern::Pebbles(pebbles) => scatter_pebbles(pebbles, u, v, seed),
        Pattern::Blades(blades) => scatter_blades(blades, u, v, seed),
        Pattern::Ripples(ripples) => ripple(ripples, u, v, seed),
        Pattern::Shapes(shapes) => {
            let (value, tone) = shapes.sample(u, v);
            Sample { value, tone }
        }
        Pattern::Streaks(streaks) => {
            let value = streaks.sample(u, v, seed);
            Sample { value, tone: value }
        }
        Pattern::Courses(courses) => coursed(courses, u, v, seed),
    }
}

/// `(u, v)` pushed by `warp` tiles of a noise `scale` cells across.
fn warped(warp: f32, scale: u32, u: f32, v: f32, seed: u32) -> (f32, f32) {
    if warp <= 0.0 {
        return (u, v);
    }
    // Five octaves, so a warped edge is ragged as well as bent.
    let du = noise::fbm(u, v, scale, 5, 0.5, noise::salt(seed, 0x7761_7270));
    let dv = noise::fbm(u, v, scale, 5, 0.5, noise::salt(seed, 0x7761_7271));
    (u + warp * du, v + warp * dv)
}

fn ridged(fbm: &Fbm, u: f32, v: f32, seed: u32) -> Sample {
    let (u, v) = warped(fbm.warp, fbm.scale, u, v, seed);
    let r = noise::ridged(u, v, fbm.scale, fbm.octaves, fbm.gain, seed);
    let value = saturate(0.5 + (r - 0.5) * fbm.contrast);
    Sample { value, tone: value }
}

fn cellular(pattern: &CellsPattern, u: f32, v: f32, seed: u32) -> Sample {
    let (u, v) = warped(pattern.warp, pattern.scale, u, v, seed);
    let Cells { border, id, .. } = noise::cells(u, v, pattern.scale, pattern.jitter, seed);
    // The border's width wanders by a noise four times finer than the cells.
    let wander = if pattern.wander > 0.0 {
        let n = noise::fbm(
            u,
            v,
            pattern.scale * 4,
            3,
            0.5,
            noise::salt(seed, 0x7761_6e64),
        );
        1.0 + pattern.wander * n
    } else {
        1.0
    };
    let width = (pattern.width * wander).max(1e-4);
    match pattern.output {
        CellsOutput::Plates => Sample {
            value: smoothstep(0.0, width, border),
            tone: unit(id),
        },
        CellsOutput::Edges => {
            let n = noise::fbm(
                u,
                v,
                pattern.scale * 8,
                2,
                0.5,
                noise::salt(seed, 0x746f_6e65),
            );
            Sample {
                value: 1.0 - smoothstep(0.0, width, border),
                tone: saturate(0.5 + 0.5 * n),
            }
        }
    }
}

/// The lattice cell and the position within it, in cells, of `(u, v)` on a
/// `grid` by `grid` lattice.
fn lattice(u: f32, v: f32, grid: u32) -> (i64, i64, f32, f32) {
    let (x, y) = (u * grid as f32, v * grid as f32);
    let (fx, fy) = (x.floor(), y.floor());
    (fx as i64, fy as i64, x - fx, y - fy)
}

fn wrap_cell(i: i64, grid: u32) -> u32 {
    i.rem_euclid(i64::from(grid)) as u32
}

fn scatter_pebbles(p: &Pebbles, u: f32, v: f32, seed: u32) -> Sample {
    let (ix, iy, fx, fy) = lattice(u, v, p.grid);
    let mut best = Sample {
        value: 0.0,
        tone: 0.0,
    };
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cell = noise::hash3(wrap_cell(ix + dx, p.grid), wrap_cell(iy + dy, p.grid), seed);
            for k in 0..p.per_cell {
                let h = noise::mix(cell ^ noise::mix(k.wrapping_add(0x5065_6262)));
                if unit(noise::mix(h ^ 1)) >= p.coverage {
                    continue;
                }
                let cx = dx as f32 + unit(noise::mix(h ^ 2));
                let cy = dy as f32 + unit(noise::mix(h ^ 3));
                let radius = lerp(p.radius[0], p.radius[1], unit(noise::mix(h ^ 4)));
                let (qx, qy) = (fx - cx, fy - cy);
                if qx * qx + qy * qy > radius * radius * 1.7 {
                    continue;
                }
                let aspect = lerp(p.aspect[0], p.aspect[1], unit(noise::mix(h ^ 5)));
                let (ax, ay) = noise::direction(noise::mix(h ^ 6));
                let along = (qx * ax + qy * ay) / radius;
                let across = (qx * -ay + qy * ax) / (radius * aspect);
                let mut d = (along * along + across * across).sqrt();
                if p.roughness > 0.0 {
                    // The outline wobbles by a noise fixed to the stone.
                    let n = noise::gradient(along * 0.5 + 0.5, across * 0.5 + 0.5, 3, h);
                    d *= 1.0 + p.roughness * n;
                }
                if d >= 1.0 {
                    continue;
                }
                let top = lerp(0.55, 1.0, unit(noise::mix(h ^ 7)));
                let value = (1.0 - d * d).sqrt() * top;
                if value > best.value {
                    best = Sample {
                        value,
                        tone: unit(noise::mix(h ^ 8)),
                    };
                }
            }
        }
    }
    best
}

fn scatter_blades(b: &Blades, u: f32, v: f32, seed: u32) -> Sample {
    let (ix, iy, fx, fy) = lattice(u, v, b.grid);
    let lean_length = (b.lean[0] * b.lean[0] + b.lean[1] * b.lean[1]).sqrt();
    let mut best = Sample {
        value: 0.0,
        tone: 0.0,
    };
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cell = noise::hash3(wrap_cell(ix + dx, b.grid), wrap_cell(iy + dy, b.grid), seed);
            let clump_x = dx as f32 + lerp(0.2, 0.8, unit(noise::mix(cell ^ 11)));
            let clump_y = dy as f32 + lerp(0.2, 0.8, unit(noise::mix(cell ^ 12)));
            for k in 0..b.per_cell {
                let h = noise::mix(cell ^ noise::mix(k.wrapping_add(0x426c_6164)));
                let rx = dx as f32 + unit(noise::mix(h ^ 1));
                let ry = dy as f32 + unit(noise::mix(h ^ 2));
                let root_x = lerp(rx, clump_x, b.clump);
                let root_y = lerp(ry, clump_y, b.clump);
                let length = lerp(b.length[0], b.length[1], unit(noise::mix(h ^ 3)));
                let (qx, qy) = (fx - root_x, fy - root_y);
                if qx * qx + qy * qy > length * length * 1.2 + 0.01 {
                    continue;
                }
                let (mut ax, mut ay) = noise::direction(noise::mix(h ^ 4));
                if lean_length > 0.0 {
                    ax += b.lean[0];
                    ay += b.lean[1];
                    let l = (ax * ax + ay * ay).sqrt();
                    if l > 1e-6 {
                        ax /= l;
                        ay /= l;
                    }
                }
                let along = qx * ax + qy * ay;
                if along <= 0.0 || along >= length {
                    continue;
                }
                let t = along / length;
                let bend = b.curve * (unit(noise::mix(h ^ 5)) * 2.0 - 1.0);
                let across = qx * -ay + qy * ax - bend * length * t * t;
                let width = lerp(b.width[0], b.width[1], unit(noise::mix(h ^ 6)));
                // Tapered to a point; a little blunt at the root.
                let half = 0.5 * width * (1.0 - t) * lerp(0.6, 1.0, saturate(t * 6.0));
                let side = across.abs();
                if side >= half {
                    continue;
                }
                let cross = 1.0 - side / half;
                let top = lerp(0.5, 1.0, unit(noise::mix(h ^ 7)));
                // Higher toward the tip, as a blade leans out of its clump,
                // and rounded across.
                let value = top * lerp(0.35, 1.0, t) * lerp(0.55, 1.0, cross);
                if value > best.value {
                    best = Sample {
                        value,
                        tone: saturate(0.65 * unit(noise::mix(h ^ 8)) + 0.35 * t),
                    };
                }
            }
        }
    }
    best
}

fn ripple(r: &Ripples, u: f32, v: f32, seed: u32) -> Sample {
    let (u, v) = warped(r.warp, r.warp_scale, u, v, seed);
    let phase = u * r.wave[0] as f32 + v * r.wave[1] as f32;
    let t = phase - phase.floor();
    let rise = if t < r.crest {
        t / r.crest
    } else {
        (1.0 - t) / (1.0 - r.crest)
    };
    let value = rise * rise * (3.0 - 2.0 * rise);
    Sample { value, tone: value }
}

/// Units in courses: 1 on a unit's face, falling to 0 in the joint; tone is
/// the unit's identity. No rows (or no columns) is one unbroken course (or
/// unit) across the tile, with no joint on its edge.
fn coursed(c: &Courses, u: f32, v: f32, seed: u32) -> Sample {
    let (u, v) = warped(c.warp, c.rows.max(c.columns).max(1), u, v, seed);
    let y = v * c.rows as f32;
    let row_floor = y.floor();
    let row = wrap_cell(row_floor as i64, c.rows.max(1));
    let fy = y - row_floor;
    let shift = match c.bond {
        Bond::Stack => 0.0,
        Bond::Half => (row % 2) as f32 * 0.5,
        Bond::Third => (row % 3) as f32 / 3.0,
        Bond::Random => unit(noise::hash3(row, 0x726f_7773, seed)),
    };
    let x = u * c.columns as f32 + shift;
    let column_floor = x.floor();
    let column = wrap_cell(column_floor as i64, c.columns.max(1));
    let fx = x - column_floor;
    // The distance to the nearest joint, in tiles.
    let along = |f: f32, n: u32| {
        if n == 0 {
            f32::MAX
        } else {
            f.min(1.0 - f) / n as f32
        }
    };
    let (dx, dy) = (along(fx, c.columns), along(fy, c.rows));
    let d = dx.min(dy);
    let value = if c.bevel > 0.0 {
        smoothstep(c.joint, c.joint + c.bevel, d)
    } else if d >= c.joint {
        1.0
    } else {
        0.0
    };
    Sample {
        value,
        tone: unit(noise::hash3(column, row, noise::salt(seed, 0x756e_6974))),
    }
}

/// The post-processing: normals and occlusion from the height, the colour
/// matched to the recipe's, the alpha, and the bytes.
fn finish(recipe: &Recipe, n: usize, fields: Fields, mask: Option<&[u8]>) -> Maps {
    let Fields {
        height,
        mut colour,
        roughness,
        metal,
        emission,
    } = fields;
    let wrap = recipe.tiles;
    let index = |x: i64, y: i64| -> usize {
        let (x, y) = if wrap {
            (x.rem_euclid(n as i64), y.rem_euclid(n as i64))
        } else {
            (x.clamp(0, n as i64 - 1), y.clamp(0, n as i64 - 1))
        };
        y as usize * n + x as usize
    };

    // Crevices: below the neighbourhood's mean height.
    let radius = ((recipe.occlusion.radius * n as f32 + 0.5).floor() as usize).max(1);
    let blurred = box_blur(&box_blur(&height, n, radius, wrap), n, radius, wrap);
    let cavity: Vec<f32> = height
        .iter()
        .zip(&blurred)
        .map(|(h, mean)| saturate((mean - h) * recipe.occlusion.strength))
        .collect();
    for (c, cavity) in colour.iter_mut().zip(&cavity) {
        let shade = 1.0 - recipe.occlusion.tint * cavity;
        for channel in c.iter_mut() {
            *channel *= shade;
        }
    }
    if let Some(spread) = recipe.spread {
        match_spread(&mut colour, n, spread);
    }
    match_colour(&mut colour, mask, recipe.colour);

    let mut albedo = Vec::with_capacity(n * n * 4);
    for (i, c) in colour.iter().enumerate() {
        albedo.extend(c.map(byte));
        albedo.push(mask.map_or(255, |mask| mask[i]));
    }

    // Slopes in tiles per tile: a height step of `relief` tiles across one
    // texel, which is `1 / n` tiles.
    let slope = recipe.relief * n as f32 * 0.5;
    let mut normal = Vec::with_capacity(n * n * 4);
    for y in 0..n as i64 {
        for x in 0..n as i64 {
            let dx = (height[index(x + 1, y)] - height[index(x - 1, y)]) * slope;
            let down = (height[index(x, y + 1)] - height[index(x, y - 1)]) * slope;
            // +Y points up the image, against the rows: n = (-dh/dx, -dh/dY, 1)
            // with Y = -row.
            let (nx, ny, nz) = (-dx, down, 1.0);
            let length = (nx * nx + ny * ny + nz * nz).sqrt();
            normal.extend([nx / length, ny / length, nz / length].map(|c| byte(c * 0.5 + 0.5)));
            normal.push(255);
        }
    }

    let mut orm = Vec::with_capacity(n * n * 4);
    // The alpha is the scene light's hold: 255 lit as any surface is, and
    // `255 - level` where a light keeps the texel at `level` whatever the
    // scene gives it.
    for (((cavity, rough), metal), glow) in cavity.iter().zip(&roughness).zip(&metal).zip(&emission)
    {
        orm.extend([
            byte(1.0 - cavity),
            byte(*rough),
            byte(*metal),
            byte(1.0 - glow),
        ]);
    }
    Maps {
        size: n as u32,
        albedo,
        normal,
        orm,
    }
}

/// How a square RGBA map changes across its wrap against inside it, along
/// one axis: the mean absolute colour difference between two neighbouring
/// lines of texels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seam {
    /// Between the last line and the first.
    pub wrap: f64,
    /// The mean over every pair of neighbouring lines inside.
    pub interior_mean: f64,
    /// The largest of them.
    pub interior_max: f64,
}

impl Seam {
    /// Seamless: the wrap is no different from the lines inside. A real
    /// seam stands out above every interior line; a feature that happens to
    /// follow the edge (a crack along a lattice line) does not.
    #[must_use]
    pub fn is_seamless(&self) -> bool {
        self.wrap <= self.interior_max * 1.1 + 0.5
    }
}

/// The [`Seam`] of a square `n` by `n` RGBA map across columns (x) and
/// across rows (y), over red, green and blue.
#[must_use]
pub fn seams(map: &[u8], n: usize) -> [Seam; 2] {
    let texel = |x: usize, y: usize| &map[(y * n + x) * 4..(y * n + x) * 4 + 3];
    let line = |a: usize, b: usize, across_columns: bool| -> f64 {
        let mut sum = 0u64;
        for i in 0..n {
            let (p, q) = if across_columns {
                (texel(a, i), texel(b, i))
            } else {
                (texel(i, a), texel(i, b))
            };
            sum += p
                .iter()
                .zip(q)
                .map(|(p, q)| u64::from(p.abs_diff(*q)))
                .sum::<u64>();
        }
        sum as f64 / (3 * n) as f64
    };
    [true, false].map(|across_columns| {
        let interior: Vec<f64> = (0..n - 1).map(|i| line(i, i + 1, across_columns)).collect();
        Seam {
            wrap: line(n - 1, 0, across_columns),
            interior_mean: interior.iter().sum::<f64>() / interior.len() as f64,
            interior_max: interior.iter().copied().fold(0.0, f64::max),
        }
    })
}

/// `[0, 1]` to a byte, rounding half up.
fn byte(value: f32) -> u8 {
    (saturate(value) * 255.0 + 0.5).floor() as u8
}

/// A box blur of `radius` texels, horizontal then vertical, by running sums
/// in a fixed order.
fn box_blur(grid: &[f32], n: usize, radius: usize, wrap: bool) -> Vec<f32> {
    let pass = |source: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0; n * n];
        let at = |line: usize, i: i64| -> f32 {
            let i = if wrap {
                i.rem_euclid(n as i64)
            } else {
                i.clamp(0, n as i64 - 1)
            } as usize;
            if horizontal {
                source[line * n + i]
            } else {
                source[i * n + line]
            }
        };
        let width = (2 * radius + 1) as f32;
        let r = radius as i64;
        for line in 0..n {
            let mut sum: f64 = (-r..=r).map(|i| f64::from(at(line, i))).sum();
            for i in 0..n {
                let value = (sum / f64::from(width)) as f32;
                if horizontal {
                    out[line * n + i] = value;
                } else {
                    out[i * n + line] = value;
                }
                let i = i as i64;
                sum += f64::from(at(line, i + r + 1)) - f64::from(at(line, i - r));
            }
        }
        out
    };
    pass(&pass(grid, true), false)
}

/// The side of the grid the spread is measured on: the originals' own
/// resolution, so the remake's tonal range is compared with the original's
/// at the scale the original has any.
const SPREAD_GRID: usize = 128;

/// The standard deviation of luma, in bytes, of `colour` box-averaged down
/// to [`SPREAD_GRID`] (or left as it is when smaller), and the mean colour.
fn spread_of(colour: &[[f32; 3]], n: usize) -> (f64, [f64; 3]) {
    let grid = SPREAD_GRID.min(n);
    let k = n / grid;
    let mut cells = Vec::with_capacity(grid * grid);
    let mut mean = [0.0f64; 3];
    for gy in 0..grid {
        for gx in 0..grid {
            let mut sum = [0.0f64; 3];
            for y in gy * k..(gy + 1) * k {
                for x in gx * k..(gx + 1) * k {
                    for (s, c) in sum.iter_mut().zip(colour[y * n + x]) {
                        *s += f64::from(c);
                    }
                }
            }
            let cell = sum.map(|s| s / (k * k) as f64);
            for (m, c) in mean.iter_mut().zip(cell) {
                *m += c;
            }
            cells.push(0.299 * cell[0] + 0.587 * cell[1] + 0.114 * cell[2]);
        }
    }
    let count = cells.len() as f64;
    let mean = mean.map(|m| m / count);
    let luma = cells.iter().sum::<f64>() / count;
    let variance = cells.iter().map(|l| (l - luma) * (l - luma)).sum::<f64>() / count;
    (variance.sqrt() * 255.0, mean)
}

/// Scale every texel's difference from the mean colour so the luma spread
/// [`spread_of`] measures is `target`: the remake keeps its original's
/// tonal range as well as its colour. The gain is held to a quarter and four
/// times, so a recipe cannot be stretched into noise.
fn match_spread(colour: &mut [[f32; 3]], n: usize, target: f32) {
    let (spread, mean) = spread_of(colour, n);
    if spread <= 1e-3 {
        return;
    }
    let gain = (f64::from(target) / spread).clamp(0.25, 4.0) as f32;
    let mean = mean.map(|m| m as f32);
    for c in colour.iter_mut() {
        for (channel, m) in c.iter_mut().zip(mean) {
            *channel = saturate(m + (*channel - m) * gain);
        }
    }
}

/// Scale each channel so the image's mean, weighted by alpha, is `target`:
/// the remake keeps its original's broad colour. Eight rounds, because
/// clamping at white pulls a bright channel's mean back down.
fn match_colour(colour: &mut [[f32; 3]], mask: Option<&[u8]>, target: Hex) {
    let target = target.floats();
    for _ in 0..8 {
        let mut sums = [0.0f64; 3];
        let mut weight = 0.0f64;
        for (i, c) in colour.iter().enumerate() {
            let w = f64::from(mask.map_or(255, |mask| mask[i]));
            for (sum, channel) in sums.iter_mut().zip(c) {
                *sum += f64::from(*channel) * w;
            }
            weight += w;
        }
        if weight <= 0.0 {
            return;
        }
        let gains: [f32; 3] = std::array::from_fn(|k| {
            let mean = (sums[k] / weight) as f32;
            if mean > 1e-4 {
                (target[k] / mean).clamp(0.25, 4.0)
            } else {
                1.0
            }
        });
        for c in colour.iter_mut() {
            for (channel, gain) in c.iter_mut().zip(gains) {
                *channel = saturate(*channel * gain);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// A recipe that uses every pattern, every mode and a mask.
    pub(crate) const EVERYTHING: &str = r##"{
        "format": 1,
        "key": "0000000000000000000000000000000000000000000000000000000000000000",
        "names": ["TEST"], "family": "ground", "kind": "rock",
        "material": "every pattern at once", "seed": 77, "tiles": true,
        "alpha": "opaque", "colour": "#7a6a58", "relief": 0.02,
        "base": { "pattern": { "fbm": { "scale": 3, "octaves": 5, "warp": 0.05 } },
                  "colours": ["#4a3a2a", "#9a8a78"], "height": 0.4, "roughness": 0.9 },
        "layers": [
          { "name": "strata", "mode": "blend", "pattern": { "ridged": { "scale": 2, "octaves": 3 } },
            "colours": ["#605040"], "opacity": 0.4, "height": 0.2 },
          { "name": "plates", "mode": "blend", "pattern": { "cells": { "scale": 5, "output": "plates", "width": 0.15, "wander": 0.4 } },
            "colours": ["#706050", "#887766"], "opacity": 0.5, "height": 0.3 },
          { "name": "cracks", "mode": "carve", "pattern": { "cells": { "scale": 5, "output": "edges", "width": 0.05, "warp": 0.02 } },
            "colours": ["#201810"], "height": 0.5 },
          { "name": "dunes", "mode": "blend", "pattern": { "ripples": { "wave": [2, 7], "warp": 0.02 } },
            "opacity": 0.2, "height": 0.1 },
          { "name": "stones", "mode": "stack", "pattern": { "pebbles": { "grid": 9, "per_cell": 2, "radius": [0.15, 0.35], "roughness": 0.2 } },
            "mask": { "pattern": { "fbm": { "scale": 2 } }, "from": 0.4, "to": 0.6 },
            "colours": ["#555048", "#a09888"], "height": 0.6, "roughness": 0.6 },
          { "name": "tufts", "mode": "stack", "pattern": { "blades": { "grid": 12, "per_cell": 5, "length": [0.4, 0.9], "width": [0.08, 0.14], "curve": 0.3, "clump": 0.7, "lean": [0.3, 0.1] } },
            "mask": { "from": 0.5, "to": 0.7 },
            "colours": ["#3a4a20", "#7a8a40"], "height": 0.8, "roughness": 0.7 }
        ]
    }"##;

    fn everything() -> Recipe {
        Recipe::parse(EVERYTHING).unwrap()
    }

    fn digest(maps: &Maps) -> String {
        let mut hasher = Sha256::new();
        for map in [&maps.albedo, &maps.normal, &maps.orm] {
            hasher.update(map);
        }
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_everything_recipe_holds() {
        // the_same_recipe_and_size_give_the_same_bytes
        // The same recipe and size give the same bytes, run to run and with
        // any number of threads.
        {
            let recipe = everything();
            let one = generate_on(&recipe, 64, None, 1).unwrap();
            let again = generate_on(&recipe, 64, None, 1).unwrap();
            let three = generate_on(&recipe, 64, None, 3).unwrap();
            let seven = generate_on(&recipe, 64, None, 7).unwrap();
            assert_eq!(one, again, "the_same_recipe_and_size_give_the_same_bytes");
            assert_eq!(one, three, "the_same_recipe_and_size_give_the_same_bytes");
            assert_eq!(one, seven, "the_same_recipe_and_size_give_the_same_bytes");
            assert_eq!(
                one.albedo.len(),
                64 * 64 * 4,
                "the_same_recipe_and_size_give_the_same_bytes"
            );
        }
        // a_seed_or_a_size_changes_the_bytes
        // A change to the seed or the size changes the bytes.
        {
            let recipe = everything();
            let mut reseeded = recipe.clone();
            reseeded.seed += 1;
            let a = generate_on(&recipe, 32, None, 2).unwrap();
            assert_ne!(
                a,
                generate_on(&reseeded, 32, None, 2).unwrap(),
                "a_seed_or_a_size_changes_the_bytes"
            );
            assert_ne!(
                a.albedo.len(),
                generate_on(&recipe, 40, None, 2).unwrap().albedo.len(),
                "a_seed_or_a_size_changes_the_bytes"
            );
        }
    }

    /// **The bytes on any machine**: pinned to what this generator made when
    /// the test was written. A change to the generator that moves this moves
    /// every cached map, and must come with a new
    /// [`crate::GENERATOR_VERSION`]; a machine on which it fails computes
    /// differently and would make a different cache.
    #[test]
    fn the_bytes_are_pinned() {
        let maps = generate_on(&everything(), 32, None, 2).unwrap();
        assert_eq!(digest(&maps), PINNED_EVERYTHING_32);
        assert_eq!(crate::GENERATOR_VERSION, 1);
    }

    const PINNED_EVERYTHING_32: &str =
        "eb87f6ba3e28ed4389dae357bfd38b18262fcc2c88b1f06d3b1e453d868d79d9";

    /// A recipe that uses the made things' vocabulary: every shape and
    /// profile, streaks, the metal channel and a mask with a second mask.
    pub(crate) const MADE_THINGS: &str = r##"{
        "format": 1,
        "key": "0000000000000000000000000000000000000000000000000000000000000000",
        "names": ["TEST"], "family": "metal-panel",
        "material": "painted steel plate, worn", "seed": 91, "tiles": true,
        "alpha": "opaque", "colour": "#5a6068", "relief": 0.01,
        "base": { "pattern": { "streaks": { "scale": [64, 2], "octaves": 3, "contrast": 0.6 } },
                  "colours": ["#9a9ea4", "#c4c8cc"], "roughness": 0.35, "metal": 1.0 },
        "layers": [
          { "name": "paint", "mode": "blend", "pattern": { "flat": { "value": 1.0 } },
            "colours": ["#4a525c"], "roughness": 0.6, "metal": 0.0 },
          { "name": "bands", "mode": "blend",
            "pattern": { "flat": { "value": 1.0 } },
            "mask": { "pattern": { "streaks": { "scale": [2, 6], "warp": 0.04 } }, "from": 0.55, "to": 0.57 },
            "colours": ["#2c3a50"], "opacity": 0.9 },
          { "name": "seams", "mode": "carve",
            "pattern": { "shapes": { "profile": "bevel", "width": 0.006, "shapes": [
              { "line": [0.0, 0.02, 1.0, 0.02], "width": 0.012 },
              { "rect": [0.2, 0.2, 0.8, 0.7], "round": 0.04, "width": 0.01 } ] } },
            "colours": ["#202428"], "height": 0.5 },
          { "name": "bore", "mode": "carve",
            "pattern": { "shapes": { "profile": "round", "width": 0.03, "shapes": [
              { "disc": [0.5, 0.85], "radius": [0.08, 0.06] } ] } },
            "colours": ["#101214"], "height": 1.0 },
          { "name": "rivets", "mode": "stack",
            "pattern": { "shapes": { "profile": "round", "width": 0.01, "shapes": [
              { "dots": [0.05, 0.05, 0.95, 0.05], "count": 10, "radius": [0.01, 0.01] } ] } },
            "colours": ["#6a7078"], "height": 0.3 },
          { "name": "marking", "mode": "blend",
            "pattern": { "shapes": { "shapes": [
              { "line": [0.3, 0.45, 0.7, 0.45], "width": 0.03, "round": 0.01, "tone": 1.0 } ] } },
            "colours": ["#e0e0e0", "#e0b020"], "roughness": 0.5 },
          { "name": "wear", "mode": "blend", "pattern": { "flat": { "value": 1.0 } },
            "mask": { "pattern": { "shapes": { "profile": "edge", "width": 0.02, "shapes": [
                        { "rect": [0.2, 0.2, 0.8, 0.7], "round": 0.04 } ] } },
                      "from": 0.3, "to": 0.6,
                      "and": { "pattern": { "fbm": { "scale": 16, "octaves": 3 } }, "from": 0.5, "to": 0.55 } },
            "colours": ["#b0b4b8"], "roughness": 0.3, "metal": 1.0 }
        ]
    }"##;

    fn made_things() -> Recipe {
        Recipe::parse(MADE_THINGS).unwrap()
    }

    /// The made things' vocabulary, pinned like [`EVERYTHING`]: a second
    /// recipe, so the first pin still holds the ground's bytes.
    #[test]
    fn the_made_things_bytes_are_pinned() {
        let maps = generate_on(&made_things(), 32, None, 2).unwrap();
        assert_eq!(digest(&maps), PINNED_MADE_THINGS_32);
        let again = generate_on(&made_things(), 32, None, 5).unwrap();
        assert_eq!(maps, again);
    }

    const PINNED_MADE_THINGS_32: &str =
        "8030b404a57de761cfaa9dcc4f3c04d4f7c6ab1feae84b38b025b76b41196025";

    /// **The metal channel**: the ORM's blue is the laid metalness, bare
    /// steel where the paint wears through and 0 under the paint.
    #[test]
    fn the_orm_blue_carries_the_metal() {
        let maps = generate_on(&made_things(), 128, None, 4).unwrap();
        let blue: Vec<u8> = maps.orm.chunks_exact(4).map(|t| t[2]).collect();
        let bare = blue.iter().filter(|&&b| b > 200).count();
        let painted = blue.iter().filter(|&&b| b < 20).count();
        assert!(bare > 20, "worn to bare steel somewhere: {bare}");
        assert!(painted > blue.len() / 2, "painted mostly: {painted}");
        // Without the wear layer nothing is bare.
        let mut unworn = made_things();
        unworn.layers.retain(|layer| layer.name != "wear");
        let maps = generate_on(&unworn, 128, None, 4).unwrap();
        assert!(maps.orm.chunks_exact(4).all(|t| t[2] == 0));
    }

    /// The made things tile too, shapes across the edge included.
    #[test]
    fn the_made_things_are_continuous_across_their_edges() {
        let maps = generate_on(&made_things(), 128, None, 4).unwrap();
        for (name, map) in [
            ("albedo", &maps.albedo),
            ("normal", &maps.normal),
            ("orm", &maps.orm),
        ] {
            for seam in seams(map, 128) {
                assert!(seam.is_seamless(), "{name}: {seam:?}");
            }
        }
    }

    /// A recipe that uses every part of a structure map (both upscales are
    /// pinned through two recipes; keys, areas, the clean-up, a bevel, the
    /// shading, a cut alpha, hue matching), regions kept to layers, a border
    /// mask, metal, and the courses and streaks patterns.
    pub(crate) const STRUCTURED: &str = r##"{
        "format": 1,
        "key": "0000000000000000000000000000000000000000000000000000000000000000",
        "names": ["TEST"], "family": "facade",
        "material": "every part of a structure map", "seed": 91, "tiles": true,
        "alpha": "graded", "colour": "#6a5a50", "relief": 0.02,
        "base": { "pattern": { "streaks": { "scale": [24, 3], "octaves": 3, "contrast": 1.5 } },
                  "colours": ["#504038", "#8a7a6a"], "roughness": 0.85 },
        "layers": [
          { "name": "bricks", "mode": "stack", "regions": ["wall"],
            "pattern": { "courses": { "rows": 16, "columns": 6, "bond": "half", "joint": 0.004, "bevel": 0.006, "warp": 0.002 } },
            "colours": ["#7a4030", "#9a5a40"], "height": 0.5, "roughness": 0.9 },
          { "name": "shingles", "mode": "blend", "regions": ["wall"],
            "pattern": { "courses": { "rows": 9, "columns": 5, "bond": "third", "joint": 0.01 } },
            "colours": ["#606060"], "opacity": 0.2 },
          { "name": "planks", "mode": "blend", "regions": ["frame"],
            "pattern": { "courses": { "rows": 7, "columns": 2, "bond": "random", "joint": 0.005 } },
            "opacity": 0.5, "height": 0.2 },
          { "name": "frame edge", "mode": "blend", "regions": ["frame", "glass"],
            "mask": { "border": true, "from": 0.03, "to": 0.0 },
            "colours": ["#d0d0d0"], "opacity": 0.6, "metal": 1.0, "roughness": 0.3,
            "pattern": { "flat": { "value": 1.0 } } }
        ],
        "structure": {
          "upscale": "nearest", "blur": 1, "clean": 1, "bevel": 0.01, "cut": true,
          "regions": [
            { "name": "wall", "keys": ["#a08070", "#907060"], "shade": 0.4 },
            { "name": "glass", "keys": ["#101820"], "paint": "#203040", "height": -0.8,
              "roughness": 0.05, "metal": 0.0 },
            { "name": "frame", "areas": [[2, 2, 6, 14]], "paint": "#c0c0c0", "height": 0.3,
              "roughness": 0.4, "metal": 0.5, "shade": 1.0 }
          ]
        }
    }"##;

    /// A 16 by 16 original for [`STRUCTURED`]: a warm wall with a dark
    /// window and a brighter streak, solid in a disc with soft edge texels.
    fn structured_original() -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..16i32 {
            for x in 0..16i32 {
                let window = (8..13).contains(&x) && (4..11).contains(&y);
                let c: [u8; 3] = if window {
                    [16, 24, 32]
                } else if x == 4 {
                    [170, 140, 120]
                } else {
                    [150 - (y * 3) as u8, 120, 100]
                };
                let (dx, dy) = (x * 2 - 15, y * 2 - 15);
                let r = dx * dx + dy * dy;
                let a = if r < 180 {
                    255
                } else if r < 230 {
                    140
                } else {
                    0
                };
                rgba.extend([c[0], c[1], c[2], a]);
            }
        }
        rgba
    }

    fn structured(upscale: &str, by: &str) -> (Recipe, Vec<u8>) {
        let rgba = structured_original();
        let text = STRUCTURED
            .replace("\"nearest\"", &format!("\"{upscale}\", \"by\": \"{by}\""))
            .replace(
                "0000000000000000000000000000000000000000000000000000000000000000",
                &pixel_key(16, 16, &rgba).unwrap().hex(),
            );
        (Recipe::parse(&text).unwrap(), rgba)
    }

    /// **The structured bytes on any machine**, pinned like
    /// [`PINNED_EVERYTHING_32`], through both upscales and both matches.
    #[test]
    fn the_structured_bytes_are_pinned() {
        let mut digests = Vec::new();
        for (upscale, by) in [("nearest", "colour"), ("contour", "hue")] {
            let (recipe, rgba) = structured(upscale, by);
            let original = Original {
                width: 16,
                height: 16,
                rgba: &rgba,
            };
            let maps = generate_on(&recipe, 32, Some(original), 2).unwrap();
            assert_eq!(maps, generate_on(&recipe, 32, Some(original), 5).unwrap());
            digests.push(digest(&maps));
        }
        assert_eq!(digests, PINNED_STRUCTURED_32);
    }

    const PINNED_STRUCTURED_32: [&str; 2] = [
        "234eac47e16dc807faba7d74460915e776c76c806b8249e09ee6d38d28830952",
        "09fc8febcf1a40ab9e74581492b0f347a0e8fdef99142322f73b2524a4f1095d",
    ];

    /// A structured recipe needs its original, and the right one.
    #[test]
    fn a_structured_recipe_needs_its_original() {
        let (recipe, mut rgba) = structured("nearest", "colour");
        assert_eq!(
            generate_on(&recipe, 16, None, 1),
            Err(GenerateError::NeedsOriginal)
        );
        rgba[0] ^= 1;
        let original = Original {
            width: 16,
            height: 16,
            rgba: &rgba,
        };
        assert_eq!(
            generate_on(&recipe, 16, Some(original), 1),
            Err(GenerateError::WrongOriginal)
        );
    }

    /// The structure lands where the original put it: the window's texels
    /// are the glass's paint, recessed, glossy; the traced frame is metal; a
    /// cut alpha has no partial texels but along its edge.
    #[test]
    fn the_layout_is_kept_and_each_region_has_its_finish() {
        let (recipe, rgba) = structured("nearest", "colour");
        let original = Original {
            width: 16,
            height: 16,
            rgba: &rgba,
        };
        let n = 64;
        let maps = generate_on(&recipe, n, Some(original), 2).unwrap();
        let at = |map: &[u8], x: usize, y: usize| map[(y * 64 + x) * 4..][..4].to_vec();
        // Window texel (10, 7) is new texels 40..44 by 28..32; a wall texel
        // (6, 12) is 24..28 by 48..52; the frame area holds texel (3, 8).
        let glass = at(&maps.albedo, 42, 30);
        let wall = at(&maps.albedo, 26, 50);
        assert!(glass[0] < wall[0] / 2, "{glass:?} {wall:?}");
        assert!(at(&maps.orm, 42, 30)[1] < 40, "glass is glossy");
        assert!(at(&maps.orm, 14, 34)[2] > 100, "the frame is metal");
        assert_eq!(at(&maps.orm, 26, 50)[2], 0, "the wall is not");
        let partial = maps
            .albedo
            .chunks_exact(4)
            .filter(|t| t[3] > 0 && t[3] < 255)
            .count();
        assert!(
            partial < 64 * 4 * 2,
            "a cut edge, not a graded ramp: {partial}"
        );
    }

    /// A recipe with lights (T3e): a share of a structure's windows lit in a
    /// colour of their own, and a lamp painted by a shape at less than full
    /// strength.
    pub(crate) const EMISSIVE: &str = r##"{
        "format": 1,
        "key": "0000000000000000000000000000000000000000000000000000000000000000",
        "names": ["TEST"], "family": "facade",
        "material": "a wall with lit windows and a lamp", "seed": 17, "tiles": true,
        "alpha": "opaque", "colour": "#5a5048", "relief": 0.02,
        "base": { "pattern": { "fbm": { "scale": 6, "octaves": 3 } },
                  "colours": ["#504840", "#7a7068"], "roughness": 0.9 },
        "layers": [
          { "name": "glass", "mode": "blend", "pattern": { "flat": { "value": 1.0 } },
            "regions": ["glass"], "colours": ["#101418"], "roughness": 0.1 }
        ],
        "emission": [
          { "name": "lit windows", "regions": ["glass"], "lit": 0.5, "colour": "#ffd080" },
          { "name": "lamp", "strength": 0.6,
            "mask": { "pattern": { "shapes": { "shapes": [ { "disc": [0.5, 0.94], "radius": [0.03, 0.03] } ] } },
                      "from": 0.4, "to": 0.6 } }
        ],
        "structure": { "upscale": "nearest", "regions": [
            { "name": "wall", "keys": ["#968c82"] },
            { "name": "glass", "keys": ["#141414"], "height": -0.5 } ] }
    }"##;

    /// A 16 by 16 wall with four dark 3 by 3 windows.
    fn windows_original() -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..16 {
            for x in 0..16 {
                let window = [2usize, 9].iter().any(|&x0| (x0..x0 + 3).contains(&x))
                    && [2usize, 9].iter().any(|&y0| (y0..y0 + 3).contains(&y));
                let c: [u8; 3] = if window {
                    [20, 20, 20]
                } else {
                    [150, 140, 130]
                };
                rgba.extend([c[0], c[1], c[2], 255]);
            }
        }
        rgba
    }

    fn emissive() -> (Recipe, Vec<u8>) {
        let rgba = windows_original();
        let text = EMISSIVE.replace(
            "0000000000000000000000000000000000000000000000000000000000000000",
            &pixel_key(16, 16, &rgba).unwrap().hex(),
        );
        (Recipe::parse(&text).unwrap(), rgba)
    }

    /// **The emissive bytes on any machine**, pinned like the others, on
    /// any number of threads.
    #[test]
    fn the_emissive_bytes_are_pinned() {
        let (recipe, rgba) = emissive();
        let original = Original {
            width: 16,
            height: 16,
            rgba: &rgba,
        };
        let maps = generate_on(&recipe, 32, Some(original), 2).unwrap();
        assert_eq!(maps, generate_on(&recipe, 32, Some(original), 7).unwrap());
        assert_eq!(digest(&maps), PINNED_EMISSIVE_32);
    }

    const PINNED_EMISSIVE_32: &str =
        "8b2bdd84a0f00f7c1780657b4bc3ece1ca1633fb345ff55a1a369ec0b0a7c155";

    #[test]
    fn window_masks_keep_day_paint_and_select_the_same_strict_subset() {
        let (mut recipe, rgba) = emissive();
        recipe.emission.retain(|e| e.name == "lamp");
        let original = Original {
            width: 16,
            height: 16,
            rgba: &rgba,
        };
        let old = generate_on(&recipe, 64, Some(original), 1).unwrap();
        let old_digest = recipe.digest();
        recipe.windows = Some(crate::recipe::Windows {
            format: 2,
            regions: vec!["glass".into()],
            lit: 0.35,
        });
        assert_ne!(recipe.digest(), old_digest, "new cache identity");
        let current = generate_on(&recipe, 64, Some(original), 1).unwrap();
        assert_eq!(current.albedo, old.albedo, "day paint and alpha unchanged");
        assert_eq!(
            current.orm, old.orm,
            "existing lamp emission and material bytes unchanged"
        );
        assert_eq!(
            current,
            generate_on(&recipe, 64, Some(original), 7).unwrap()
        );
        let selection = |size: usize| {
            let maps = generate_on(&recipe, size as u32, Some(original), 2).unwrap();
            [(3, 3), (10, 3), (3, 10), (10, 10)].map(|(x, y)| {
                let i = ((2 * y + 1) * size / 32 * size + (2 * x + 1) * size / 32) * 4;
                assert!(matches!(maps.normal[i + 3], 0 | 128));
                maps.normal[i + 3] == 0
            })
        };
        let selected = selection(64);
        assert_eq!(selected.iter().filter(|&&v| v).count(), 1);
        assert_eq!(selection(128), selected);
        for (i, pixel) in current.normal.chunks_exact(4).enumerate() {
            if pixel[3] == 255 {
                assert_eq!(
                    &current.orm[4 * i..4 * i + 4],
                    &old.orm[4 * i..4 * i + 4],
                    "lamp and wall unchanged"
                );
            }
        }
        recipe.windows.as_mut().unwrap().lit = 0.99;
        let maps = generate_on(&recipe, 64, Some(original), 1).unwrap();
        assert!(
            maps.normal
                .chunks_exact(4)
                .zip(maps.orm.chunks_exact(4))
                .any(|(n, _)| n[3] == 128)
        );
    }

    /// **What glows**: the ORM's alpha is `255 - level`. Half the four
    /// windows are lit, in the light's colour and at full level, the same
    /// two at every size; the others stay dark glass at 255; the lamp holds
    /// at 0.6; the wall is lit by the scene alone.
    #[test]
    fn a_share_of_the_windows_and_the_lamp_glow() {
        let (recipe, rgba) = emissive();
        let original = Original {
            width: 16,
            height: 16,
            rgba: &rgba,
        };
        let lit_windows = |n: usize| -> Vec<bool> {
            let maps = generate_on(&recipe, n as u32, Some(original), 3).unwrap();
            // The windows' centres: original texels (3, 3), (10, 3), (3, 10)
            // and (10, 10).
            [(3, 3), (10, 3), (3, 10), (10, 10)]
                .iter()
                .map(|&(x, y)| {
                    let (x, y) = ((x * 2 + 1) * n / 32, (y * 2 + 1) * n / 32);
                    let i = (y * n + x) * 4;
                    let hold = maps.orm[i + 3];
                    let albedo = &maps.albedo[i..i + 3];
                    if hold == 0 {
                        assert!(
                            albedo[0] > albedo[2] + 40,
                            "lit in the light's colour: {albedo:?}"
                        );
                        true
                    } else {
                        assert_eq!(hold, 255, "a window is lit or not");
                        assert!(albedo[0] < 80, "dark glass: {albedo:?}");
                        false
                    }
                })
                .collect()
        };
        let at_64 = lit_windows(64);
        assert_eq!(at_64.iter().filter(|&&lit| lit).count(), 2, "{at_64:?}");
        assert_eq!(lit_windows(128), at_64, "the same windows at every size");
        let maps = generate_on(&recipe, 64, Some(original), 3).unwrap();
        let hold = |x: usize, y: usize| maps.orm[(y * 64 + x) * 4 + 3];
        assert_eq!(hold(32, 60), byte(1.0 - 0.6), "the lamp");
        assert_eq!(hold(32, 40), 255, "the wall");
        // A recipe without lights writes 255 everywhere, as before them.
        let mut dark = recipe.clone();
        dark.emission.clear();
        let maps = generate_on(&dark, 64, Some(original), 3).unwrap();
        assert!(maps.orm.chunks_exact(4).all(|t| t[3] == 255));
        // Lit at a share that rounds to none: still one window.
        let mut one = recipe.clone();
        one.emission[0].lit = Some(0.01);
        one.emission.truncate(1);
        let maps = generate_on(&one, 32, Some(original), 3).unwrap();
        let full = maps.orm.chunks_exact(4).filter(|t| t[3] == 0).count();
        assert_eq!(full, 6 * 6, "one window of 6 by 6 new texels");
    }

    /// The new patterns repeat once per tile.
    #[test]
    fn courses_and_streaks_repeat_once_per_tile() {
        let recipe = Recipe::parse(STRUCTURED).unwrap();
        for layer in &recipe.layers[..3] {
            for i in 0..100u32 {
                let u = unit(noise::mix(i)) * 0.999;
                let v = unit(noise::mix(i + 77)) * 0.999;
                let a = evaluate(&layer.pattern, u, v, 5);
                for (du, dv) in [(1.0, 0.0), (0.0, 1.0), (-1.0, -1.0)] {
                    let b = evaluate(&layer.pattern, u + du, v + dv, 5);
                    assert!((a.value - b.value).abs() < 2e-3, "{}", layer.name);
                    assert_eq!(a.tone, b.tone, "{}", layer.name);
                }
            }
        }
        let a = evaluate(&recipe.base.pattern, 0.3, 0.7, 5);
        let b = evaluate(&recipe.base.pattern, 1.3, -0.3, 5);
        assert!((a.value - b.value).abs() < 2e-3);
    }

    /// The mean absolute difference between neighbouring texels across the
    /// wrap (last column to first, last row to first) and inside the image.
    fn seam_and_interior(map: &[u8], n: usize) -> (f64, f64) {
        let texel = |x: usize, y: usize| &map[(y * n + x) * 4..(y * n + x) * 4 + 3];
        let diff = |a: &[u8], b: &[u8]| -> f64 {
            a.iter()
                .zip(b)
                .map(|(a, b)| f64::from(a.abs_diff(*b)))
                .sum::<f64>()
                / 3.0
        };
        let mut seam = 0.0;
        for i in 0..n {
            seam += diff(texel(n - 1, i), texel(0, i));
            seam += diff(texel(i, n - 1), texel(i, 0));
        }
        seam /= (2 * n) as f64;
        let mut interior = 0.0;
        let mut count = 0.0;
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                interior += diff(texel(x, y), texel(x + 1, y));
                interior += diff(texel(x, y), texel(x, y + 1));
                count += 2.0;
            }
        }
        (seam, interior / count)
    }

    /// **Seamless**: across the edge a tiling map changes no more than it
    /// does between any two neighbouring texels inside it, in every map.
    #[test]
    fn a_tiling_recipe_is_continuous_across_its_edges() {
        let maps = generate_on(&everything(), 128, None, 4).unwrap();
        for (name, map) in [
            ("albedo", &maps.albedo),
            ("normal", &maps.normal),
            ("orm", &maps.orm),
        ] {
            let (seam, interior) = seam_and_interior(map, 128);
            assert!(
                seam <= interior * 1.25 + 0.5,
                "{name}: seam {seam:.2} against interior {interior:.2}"
            );
        }
    }

    /// The control: an image that does not tile fails the same measure.
    #[test]
    fn the_seam_measure_sees_a_seam() {
        let n = 64;
        let mut ramp = Vec::new();
        for _y in 0..n {
            for x in 0..n {
                let c = (x * 4) as u8;
                ramp.extend([c, c, c, 255]);
            }
        }
        let (seam, interior) = seam_and_interior(&ramp, n);
        assert!(seam > interior * 1.25 + 0.5, "{seam} {interior}");
        let [across_columns, across_rows] = seams(&ramp, n);
        assert!(!across_columns.is_seamless(), "{across_columns:?}");
        assert!(across_rows.is_seamless(), "{across_rows:?}");
    }

    /// The albedo's mean is the recipe's colour.
    #[test]
    fn the_albedo_keeps_the_broad_colour() {
        let recipe = everything();
        let maps = generate_on(&recipe, 64, None, 2).unwrap();
        for k in 0..3 {
            let mean = maps
                .albedo
                .chunks_exact(4)
                .map(|t| f64::from(t[k]))
                .sum::<f64>()
                / (64.0 * 64.0);
            let target = f64::from(recipe.colour.0[k]);
            assert!(
                (mean - target).abs() < 2.0,
                "channel {k}: {mean} vs {target}"
            );
        }
        assert!(maps.albedo.chunks_exact(4).all(|t| t[3] == 255));
        assert!(maps.orm.chunks_exact(4).all(|t| t[2] == 0 && t[3] == 255));
    }

    /// The normal map's convention: a cone's upper flank (smaller rows)
    /// leans its normal up the image, +Y, so green is above 128 there; its
    /// left flank leans left, red below 128; flat is (128, 128, 255).
    #[test]
    fn a_mound_leans_its_normals_outward_in_the_plus_y_convention() {
        let mut recipe = everything();
        recipe.layers.clear();
        recipe.base.pattern = Pattern::Flat { value: 0.0 };
        let flat = generate_on(&recipe, 16, None, 1).unwrap();
        assert!(
            flat.normal
                .chunks_exact(4)
                .all(|t| t == [128, 128, 255, 255])
        );

        recipe.relief = 0.5;
        let n = 64;
        let height: Vec<f32> = (0..n * n)
            .map(|i| {
                let (x, y) = ((i % n) as f32 - 32.0, (i / n) as f32 - 32.0);
                (1.0 - (x * x + y * y).sqrt() / 20.0).max(0.0)
            })
            .collect();
        let fields = Fields {
            height,
            colour: vec![[0.5; 3]; n * n],
            roughness: vec![0.5; n * n],
            metal: vec![0.0; n * n],
            emission: vec![0.0; n * n],
        };
        let maps = finish(&recipe, n, fields, None);
        let at = |x: usize, y: usize| &maps.normal[(y * n + x) * 4..][..4];
        assert!(at(32, 22)[1] > 140, "above the peak: {:?}", at(32, 22));
        assert!(at(32, 42)[1] < 116, "below the peak: {:?}", at(32, 42));
        assert!(at(22, 32)[0] < 116, "left of the peak: {:?}", at(22, 32));
        assert!(at(42, 32)[0] > 140, "right of the peak: {:?}", at(42, 32));
    }

    #[test]
    fn sizes_outside_the_range_and_a_missing_original_are_refused() {
        let recipe = everything();
        assert_eq!(
            generate_on(&recipe, 4, None, 1),
            Err(GenerateError::Size(4))
        );
        assert_eq!(
            generate_on(&recipe, 8192, None, 1),
            Err(GenerateError::Size(8192))
        );
        let mut keyed = recipe.clone();
        keyed.alpha = Alpha::Keyed;
        assert_eq!(
            generate_on(&keyed, 16, None, 1),
            Err(GenerateError::NeedsOriginal)
        );
        let rgba = [255u8; 4 * 4 * 4];
        let original = Original {
            width: 4,
            height: 4,
            rgba: &rgba,
        };
        assert_eq!(
            generate_on(&keyed, 16, Some(original), 1),
            Err(GenerateError::WrongOriginal)
        );
    }

    /// A keyed recipe carries its original's mask, edge-aware and tiling.
    #[test]
    fn a_keyed_recipe_carries_its_originals_mask() {
        let mut rgba = Vec::new();
        for y in 0..16u8 {
            for x in 0..16u8 {
                let solid = (x / 4 + y / 4) % 2 == 0;
                rgba.extend([200, 100, 50, if solid { 255 } else { 0 }]);
            }
        }
        let mut recipe = everything();
        recipe.alpha = Alpha::Keyed;
        recipe.key = pixel_key(16, 16, &rgba).unwrap().hex();
        let original = Original {
            width: 16,
            height: 16,
            rgba: &rgba,
        };
        let maps = generate_on(&recipe, 64, Some(original), 2).unwrap();
        let alpha: Vec<u8> = maps.albedo.chunks_exact(4).map(|t| t[3]).collect();
        assert_eq!(alpha[2 * 64 + 2], 255);
        assert_eq!(alpha[2 * 64 + 20], 0);
        let clear = alpha.iter().filter(|&&a| a < 128).count();
        assert!((clear as f32 / 4096.0 - 0.5).abs() < 0.03);
    }
}
