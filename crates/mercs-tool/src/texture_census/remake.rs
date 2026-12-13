//! `texture-remake`: the committed recipes made into maps, with a review
//! sheet per texture and an overview of the family.
//!
//! Task T3 of [the Enhanced world and VR plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md),
//! summarised in `docs/design/texture-generator.md`. It reads the archive's
//! images (not its scenes), finds each recipe's original by key, makes the
//! recipe's maps with `mercs_texgen::generate`, and writes, into a directory
//! that must not exist yet:
//!
//! - `remake.json`: per recipe its key, digest, size, the time it took, the
//!   albedo's mean against the recipe's colour, and each map's seams
//!   (`mercs_texgen::seams`, across columns then rows);
//! - `originals.csv`: per original of the recipes' families, its broad
//!   colour and the colours at the 10th, 50th and 90th percentile of
//!   luminance, which recipes take their ramps from;
//! - `originals/<NAME>.png`: each of those originals as the archive holds
//!   it, alpha and all, for authoring recipes against;
//! - `sheets/<NAME>.png`: the original beside the remake at one display
//!   scale (albedo, normal, ORM and a lit preview; the structure map traced
//!   from the original, in false colour, where the recipe has one), each
//!   tiled three by three to show its seams, and a crop of the remake at one
//!   texel a pixel (at the centre of a structured one); where the recipe has
//!   lights (T3e), the light alone (the albedo at the level the ORM's alpha
//!   holds) and the lit preview at night, a fifth of its light with the held
//!   light as a floor, as the GPU world draws it. A keyed or graded
//!   remake is drawn over the sheet's background, as its original is. A
//!   facade is drawn as it stands on a wall, its rows flipped: the faces put
//!   an image's first row at the ground;
//! - `sheets/overview_NN.png`: every original beside its remake, small.
//!
//! Levers, all optional:
//!
//! - `MERCS_TEXGEN_SIZE`: the maps' size, 2048 by default (1024 is the
//!   lower tier);
//! - `MERCS_TEXGEN_MAPS`: a fresh directory to write the full maps into,
//!   `<NAME>/albedo.png`, `normal.png` and `orm.png` (not written without
//!   it: at 2048 they are 48 MB a texture uncompressed);
//! - `MERCS_TEXGEN_RECIPES`: a directory of draft recipes (every `.json`
//!   under it) to use in place of the committed ones;
//! - `MERCS_TEXGEN_ONLY`: a comma-separated list of names to make.
//!
//! Everything it writes is derived from the original's images or stands
//! beside them, so none of it goes into the repository; the directory gets
//! an ignore-everything file.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use mercs_texgen::families::{self, FamilyRow};
use mercs_texgen::recipe::{Alpha, Recipe};
use mercs_texgen::{DEFAULT_SIZE, Maps, Original, Seam, TextureKey, generate, recipes, seams};
use serde_json::{Value, json};

use super::sheet::{self, Sheet};
use super::walk;

/// Each panel's side on a texture's sheet, in sheet pixels.
const PANEL: u32 = 512;
/// Each tile's side in a three by three panel.
const TILE: u32 = 256;
/// The side of an image on the overview.
const THUMB: u32 = 192;
const OVERVIEW_COLUMNS: u32 = 6;
const OVERVIEW_ROWS: u32 = 6;
const PAD: u32 = 16;
const GAP: u32 = 16;
const LABEL_SCALE: u32 = 2;
const LABEL_H: u32 = 9 * LABEL_SCALE + 8;
const TITLE_SCALE: u32 = 3;
const TITLE_H: u32 = 9 * TITLE_SCALE + 12;
const BACKGROUND: [u8; 4] = [24, 24, 28, 255];

/// Run the command; see the module note.
///
/// # Errors
///
/// The archive or a recipe is unreadable, an output directory is not
/// fresh, a recipe's original is not in the archive, or a file cannot be
/// written.
pub fn run(archive: &Path, output: &Path) -> Result<Value, crate::DynError> {
    super::require_empty(output, "texture-remake")?;
    let size = match std::env::var("MERCS_TEXGEN_SIZE") {
        Ok(text) => text
            .parse::<u32>()
            .map_err(|_| format!("MERCS_TEXGEN_SIZE {text:?} is not a number"))?,
        Err(_) => DEFAULT_SIZE,
    };
    let maps_dir = std::env::var_os("MERCS_TEXGEN_MAPS").map(PathBuf::from);
    if let Some(dir) = &maps_dir {
        super::require_empty(dir, "texture-remake's maps")?;
    }
    let (source, mut recipes) = match std::env::var_os("MERCS_TEXGEN_RECIPES") {
        Some(dir) => {
            let dir = PathBuf::from(dir);
            (dir.display().to_string(), draft_recipes(&dir)?)
        }
        None => (
            "crates/mercs-texgen/recipes".to_owned(),
            recipes::committed()?,
        ),
    };
    if let Ok(only) = std::env::var("MERCS_TEXGEN_ONLY") {
        let wanted: BTreeSet<&str> = only.split(',').map(str::trim).collect();
        recipes.retain(|recipe| {
            recipe
                .names
                .iter()
                .any(|name| wanted.contains(name.as_str()))
        });
    }
    recipes.sort_by(|a, b| (&a.kind, a.name()).cmp(&(&b.kind, b.name())));

    let bytes = fs::read(archive).map_err(|error| format!("{}: {error}", archive.display()))?;
    let (images, pixels) = walk::images(&bytes)?;
    let mut by_key: BTreeMap<TextureKey, (u16, u16, &[u8])> = BTreeMap::new();
    for record in images.values() {
        if let (Some(key), Some(rgba)) = (record.key, pixels.get(&record.id)) {
            by_key
                .entry(key)
                .or_insert((record.width, record.height, rgba.as_slice()));
        }
    }
    let rows = families::table()?;

    fs::create_dir_all(output.join("sheets"))?;
    fs::write(output.join(".gitignore"), "*\n")?;
    write_originals(output, &rows, &recipes, &by_key)?;

    let mut entries = Vec::new();
    let mut thumbs = Vec::new();
    for recipe in &recipes {
        let key = recipe.texture_key();
        let &(width, height, rgba) = by_key.get(&key).ok_or_else(|| {
            format!(
                "recipe {} names key {} and no image in the archive has it",
                recipe.name(),
                recipe.key
            )
        })?;
        let original = Original {
            width,
            height,
            rgba,
        };
        let started = Instant::now();
        let maps = generate(recipe, size, Some(original))?;
        let seconds = started.elapsed().as_secs_f64();
        eprintln!("texture-remake: {} in {seconds:.1} s", recipe.name());
        let mean = mean_colour(&maps.albedo);
        let seams = [
            ("albedo", seams(&maps.albedo, maps.size as usize)),
            ("normal", seams(&maps.normal, maps.size as usize)),
            ("orm", seams(&maps.orm, maps.size as usize)),
        ];
        if let Some(dir) = &maps_dir {
            let folder = dir.join(recipe.name());
            fs::create_dir_all(&folder)?;
            for (name, map) in [
                ("albedo", &maps.albedo),
                ("normal", &maps.normal),
                ("orm", &maps.orm),
            ] {
                fs::write(
                    folder.join(format!("{name}.png")),
                    png(maps.size, maps.size, map),
                )?;
            }
        }
        let drawn = texture_sheet(recipe, &original, &maps);
        let file = format!("sheets/{}.png", recipe.name());
        fs::write(
            output.join(&file),
            mercs_render::png::encode_rgba(drawn.width, drawn.height, &drawn.pixels),
        )?;
        let (side, square) = rgba_square(&original, recipe.alpha != Alpha::Opaque);
        let mut thumb = shrink(&maps.albedo, maps.size, THUMB);
        if recipe.alpha != Alpha::Opaque {
            thumb = over_background(&thumb);
        }
        thumbs.push(if recipe.family == "facade" {
            // Upright, as on its sheet.
            (
                recipe.name().to_owned(),
                (side, flipped(&square, side)),
                flipped(&thumb, THUMB),
            )
        } else {
            (recipe.name().to_owned(), (side, square), thumb)
        });
        entries.push(json!({
            "name": recipe.name(),
            "names": recipe.names,
            "key": recipe.key,
            "kind": recipe.kind,
            "digest": hex(&recipe.digest()),
            "size": size,
            "seconds": (seconds * 10.0).round() / 10.0,
            "colour": recipe.colour.to_string(),
            "albedo_mean": format!("#{:02x}{:02x}{:02x}", mean[0], mean[1], mean[2]),
            "seamless": seams.iter().all(|(_, axes)| axes.iter().all(Seam::is_seamless)),
            "windows": recipe.windows,
            "window_preview_note": recipe.windows.as_ref().map(|_| "Glass reflection and authored-night warm emission require the client. These sheets show daytime albedo and generic lighting only; Normal alpha holds window states; ORM alpha remains the existing lamps."),
            "lights": recipe.emission.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            "lit_share": round3(
                maps.orm.chunks_exact(4).filter(|t| t[3] < 255).count() as f64
                    / (maps.size as f64 * maps.size as f64)
            ),
            "seams": seams.iter().map(|(name, axes)| (name.to_string(), json!(axes.map(|axis| json!({
                "wrap": round3(axis.wrap),
                "interior_mean": round3(axis.interior_mean),
                "interior_max": round3(axis.interior_max),
            }))))).collect::<serde_json::Map<_, _>>(),
            "sheet": file,
        }));
    }
    let overview = write_overview(output, &thumbs)?;
    let summary = json!({
        "command": "texture-remake",
        "recipes": source,
        "generator_version": mercs_texgen::GENERATOR_VERSION,
        "size": size,
        "maps": maps_dir.map(|dir| dir.display().to_string()),
        "count": entries.len(),
        "overview": overview,
        "textures": entries,
    });
    fs::write(
        output.join("remake.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    Ok(summary)
}

/// Every `.json` under `dir`, parsed, in path order.
fn draft_recipes(dir: &Path) -> Result<Vec<Recipe>, crate::DynError> {
    let mut paths = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                paths.push(path);
            }
        }
    }
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path)?;
            Recipe::parse(&text).map_err(|error| format!("{}: {error}", path.display()).into())
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let pixels: Vec<[u8; 4]> = rgba
        .chunks_exact(4)
        .map(|t| [t[0], t[1], t[2], t[3]])
        .collect();
    mercs_render::png::encode_rgba(width, height, &pixels)
}

/// The mean colour of an RGBA map, weighted by alpha.
fn mean_colour(rgba: &[u8]) -> [u8; 3] {
    let mut sums = [0u64; 3];
    let mut weight = 0u64;
    for t in rgba.chunks_exact(4) {
        let w = u64::from(t[3]);
        for k in 0..3 {
            sums[k] += u64::from(t[k]) * w;
        }
        weight += w;
    }
    sums.map(|s| (s + weight / 2).checked_div(weight).unwrap_or(0) as u8)
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Rec. 601 luma of a byte triple, for sorting.
fn luma(t: &[u8]) -> u32 {
    299 * u32::from(t[0]) + 587 * u32::from(t[1]) + 114 * u32::from(t[2])
}

/// The original's colours at luminance percentiles: each the mean of the
/// texels in a five-percent band about it.
fn percentile_colours(rgba: &[u8], at: &[f64]) -> Vec<[u8; 3]> {
    let mut texels: Vec<&[u8]> = rgba.chunks_exact(4).collect();
    texels.sort_by_key(|t| luma(t));
    let n = texels.len();
    at.iter()
        .map(|p| {
            let centre = (p * n as f64) as usize;
            let half = (n / 40).max(1);
            let band = &texels[centre.saturating_sub(half)..(centre + half).min(n)];
            let mut sums = [0u64; 3];
            for t in band {
                for k in 0..3 {
                    sums[k] += u64::from(t[k]);
                }
            }
            sums.map(|s| (s / band.len() as u64) as u8)
        })
        .collect()
}

fn write_originals(
    output: &Path,
    rows: &[FamilyRow],
    recipes: &[Recipe],
    by_key: &BTreeMap<TextureKey, (u16, u16, &[u8])>,
) -> std::io::Result<()> {
    let wanted: BTreeSet<&str> = recipes.iter().map(|r| r.family.as_str()).collect();
    let made: BTreeSet<&str> = recipes.iter().map(|r| r.key.as_str()).collect();
    let mut text =
        String::from("name,names,kind,material,broad_colour,p10,p50,p90,luma_spread,recipe,key\n");
    let colour = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let mut sorted: Vec<&FamilyRow> = rows
        .iter()
        .filter(|row| wanted.contains(row.family.slug()))
        .collect();
    sorted.sort_by(|a, b| (&a.kind, a.name()).cmp(&(&b.kind, b.name())));
    fs::create_dir_all(output.join("originals"))?;
    for row in sorted {
        let Some(&(width, height, rgba)) = by_key.get(&row.key) else {
            continue;
        };
        fs::write(
            output.join(format!("originals/{}.png", row.name())),
            png(u32::from(width), u32::from(height), rgba),
        )?;
        let p = percentile_colours(rgba, &[0.1, 0.5, 0.9]);
        let lumas: Vec<f64> = rgba
            .chunks_exact(4)
            .map(|t| f64::from(luma(t)) / 1000.0)
            .collect();
        let mean = lumas.iter().sum::<f64>() / lumas.len() as f64;
        let spread = (lumas.iter().map(|l| (l - mean) * (l - mean)).sum::<f64>()
            / lumas.len() as f64)
            .sqrt();
        let hex = row.key.hex();
        text.push_str(&format!(
            "{},{},{},\"{}\",{},{},{},{},{:.1},{},{}\n",
            row.name(),
            row.names.join("|"),
            row.kind,
            row.material.replace('"', "'"),
            colour(row.broad_colour),
            colour(p[0]),
            colour(p[1]),
            colour(p[2]),
            spread,
            if made.contains(hex.as_str()) {
                "yes"
            } else {
                "no"
            },
            hex,
        ));
    }
    fs::write(output.join("originals.csv"), text)
}

/// The original as an opaque square RGBA image, its side the longer of its
/// two, for the sheets: alpha composited over the sheet's background where
/// the device draws it, and ignored where it does not (an opaque record may
/// store any alpha byte; `mercs_texgen::key`).
fn rgba_square(original: &Original, alpha_drawn: bool) -> (u32, Vec<u8>) {
    let (w, h) = (u32::from(original.width), u32::from(original.height));
    let side = w.max(h);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let (sx, sy) = (x * w / side, y * h / side);
            let t = &original.rgba[((sy * w + sx) * 4) as usize..][..4];
            let a = if alpha_drawn { u32::from(t[3]) } else { 255 };
            for k in 0..3 {
                out.push(
                    ((u32::from(t[k]) * a + u32::from(BACKGROUND[k]) * (255 - a)) / 255) as u8,
                );
            }
            out.push(255);
        }
    }
    (side, out)
}

/// A square RGBA map resampled to `side`: a box average when shrinking,
/// nearest when growing.
fn shrink(rgba: &[u8], size: u32, side: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    if size <= side {
        for y in 0..side {
            for x in 0..side {
                let (sx, sy) = (x * size / side, y * size / side);
                out.extend_from_slice(&rgba[((sy * size + sx) * 4) as usize..][..4]);
            }
        }
        return out;
    }
    // Each pixel averages the texels from its own first to the next pixel's,
    // so a size that is no whole multiple of the side is still shown whole.
    let span = |i: u32| (i * size / side)..((i + 1) * size / side);
    for y in 0..side {
        for x in 0..side {
            let mut sums = [0u32; 4];
            let mut count = 0;
            for sy in span(y) {
                for sx in span(x) {
                    let i = ((sy * size + sx) * 4) as usize;
                    for c in 0..4 {
                        sums[c] += u32::from(rgba[i + c]);
                    }
                    count += 1;
                }
            }
            out.extend(sums.map(|s| ((s + count / 2) / count) as u8));
        }
    }
    out
}

/// The albedo lit by its normal map from the upper left, with its
/// occlusion: how the relief reads under a low sun.
fn lit(maps: &Maps, upright: bool) -> Vec<u8> {
    // Drawn upright (a facade, its rows flipped on the sheet), the light
    // comes from the image's lower left, so it reads from the upper left.
    let light = {
        let (x, y, z) = (-0.45f32, if upright { -0.55f32 } else { 0.55f32 }, 0.7f32);
        let l = (x * x + y * y + z * z).sqrt();
        [x / l, y / l, z / l]
    };
    let flat = 0.3 + 0.7 * light[2];
    let mut out = Vec::with_capacity(maps.albedo.len());
    for ((a, n), o) in maps
        .albedo
        .chunks_exact(4)
        .zip(maps.normal.chunks_exact(4))
        .zip(maps.orm.chunks_exact(4))
    {
        let v = |b: u8| f32::from(b) / 255.0 * 2.0 - 1.0;
        let d = (v(n[0]) * light[0] + v(n[1]) * light[1] + v(n[2]) * light[2]).max(0.0);
        let shade = (0.3 + 0.7 * d) / flat * (0.7 + 0.3 * f32::from(o[0]) / 255.0);
        for channel in &a[..3] {
            out.push((f32::from(*channel) * shade).clamp(0.0, 255.0) as u8);
        }
        out.push(255);
    }
    out
}

struct Canvas(Sheet);

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Canvas(Sheet {
            width,
            height,
            pixels: vec![BACKGROUND; (width * height) as usize],
        })
    }

    /// Draw a square RGBA image of side `size` at `(x, y)` as `side` pixels.
    fn image(&mut self, x: u32, y: u32, rgba: &[u8], size: u32, side: u32) {
        let scaled = shrink(rgba, size, side);
        self.blit(x, y, &scaled, side, side);
    }

    fn blit(&mut self, x: u32, y: u32, rgba: &[u8], width: u32, height: u32) {
        for row in 0..height {
            for column in 0..width {
                let i = ((row * width + column) * 4) as usize;
                let (px, py) = (x + column, y + row);
                if px < self.0.width && py < self.0.height {
                    self.0.pixels[(py * self.0.width + px) as usize] =
                        [rgba[i], rgba[i + 1], rgba[i + 2], 255];
                }
            }
        }
    }

    /// The image tiled three by three, each tile `tile` pixels.
    fn tiled(&mut self, x: u32, y: u32, rgba: &[u8], size: u32, tile: u32) {
        let scaled = shrink(rgba, size, tile);
        for ty in 0..3 {
            for tx in 0..3 {
                self.blit(x + tx * tile, y + ty * tile, &scaled, tile, tile);
            }
        }
    }

    fn text(&mut self, x: u32, y: u32, label: &str, scale: u32) {
        sheet::text(&mut self.0, x, y, label, scale);
    }
}

/// The `side` by `side` texels of a map from `(at, at)`, at one texel a
/// pixel.
fn crop(rgba: &[u8], size: u32, at: u32, side: u32) -> Vec<u8> {
    let side = side.min(size);
    let at = at.min(size - side);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for y in at..at + side {
        let start = ((y * size + at) * 4) as usize;
        out.extend_from_slice(&rgba[start..start + (side * 4) as usize]);
    }
    out
}

/// Straight RGBA composited over the sheet's background, opaque.
fn over_background(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4)
        .flat_map(|t| {
            let a = u32::from(t[3]);
            let c = |k: usize| {
                ((u32::from(t[k]) * a + u32::from(BACKGROUND[k]) * (255 - a)) / 255) as u8
            };
            [c(0), c(1), c(2), 255]
        })
        .collect()
}

/// A square RGBA image's rows in reverse order.
fn flipped(rgba: &[u8], side: u32) -> Vec<u8> {
    let row = (side * 4) as usize;
    rgba.chunks_exact(row).rev().flatten().copied().collect()
}

/// Distinct colours for a structure map's regions on the sheet.
const REGION_COLOURS: [[u8; 3]; 10] = [
    [230, 25, 75],
    [60, 180, 75],
    [255, 225, 25],
    [0, 130, 200],
    [245, 130, 48],
    [145, 30, 180],
    [70, 240, 240],
    [240, 50, 230],
    [210, 245, 60],
    [250, 190, 212],
];

/// The recipe's structure map at `side`, its regions in false colour, its
/// height as shading: what the remake traced from the original.
fn structure_panel(recipe: &Recipe, original: &Original, side: u32) -> Option<Vec<u8>> {
    let structure = recipe.structure.as_ref()?;
    let map = mercs_texgen::structure::trace(
        structure,
        original,
        recipe.alpha != Alpha::Opaque,
        recipe.tiles,
        side,
    );
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for (region, height) in map.region.iter().zip(&map.height) {
        let c = REGION_COLOURS[usize::from(*region) % REGION_COLOURS.len()];
        let shade = (0.75 + 0.25 * height).clamp(0.3, 1.0);
        out.extend(c.map(|v| (f32::from(v) * shade) as u8));
        out.push(255);
    }
    Some(out)
}

/// How much of its light a lit preview keeps at night, on the sheets.
const NIGHT: f32 = 0.2;

/// **The light a recipe holds** (T3e): each texel's albedo at the level the
/// ORM's alpha holds (`255 - alpha`), black where it holds none.
fn held(maps: &Maps) -> Vec<u8> {
    maps.albedo
        .chunks_exact(4)
        .zip(maps.orm.chunks_exact(4))
        .flat_map(|(a, o)| {
            let level = f32::from(255 - o[3]) / 255.0;
            let c = |k: usize| (f32::from(a[k]) * level).round() as u8;
            [c(0), c(1), c(2), 255]
        })
        .collect()
}

/// The lit preview at night: [`NIGHT`] of its light, with the held light as
/// a floor under it, as the GPU world's law has it.
fn at_night(shaded: &[u8], held: &[u8]) -> Vec<u8> {
    shaded
        .chunks_exact(4)
        .zip(held.chunks_exact(4))
        .flat_map(|(s, h)| {
            let c = |k: usize| ((f32::from(s[k]) * NIGHT).round() as u8).max(h[k]);
            [c(0), c(1), c(2), s[3]]
        })
        .collect()
}

fn texture_sheet(recipe: &Recipe, original: &Original, maps: &Maps) -> Sheet {
    let n = maps.size;
    let traced = structure_panel(recipe, original, PANEL);
    let lights = !recipe.emission.is_empty();
    let columns = 5 + u32::from(traced.is_some()) + 2 * u32::from(lights);
    let width = PAD * 2 + columns * PANEL + (columns - 1) * GAP;
    let height = PAD * 2 + TITLE_H + 2 * LABEL_H + PANEL + GAP + 3 * TILE;
    let mut canvas = Canvas::new(width, height);
    // A facade is drawn as it stands on a wall: the faces put the image's
    // first row at the ground (texel V rises with height), so its rows are
    // flipped here, the original's with the remake's.
    let upright = recipe.family == "facade";
    let title = format!(
        "T3 {} - {} - {} ({}X{} REMADE AT {n}){}",
        recipe.names.join(" = "),
        recipe.kind,
        recipe.material,
        original.width,
        original.height,
        if upright { " - SHOWN AS ON A WALL" } else { "" }
    );
    let room = ((width - 2 * PAD) / (6 * TITLE_SCALE)) as usize;
    canvas.text(
        PAD,
        PAD,
        &title.chars().take(room).collect::<String>(),
        TITLE_SCALE,
    );
    let (side, square) = rgba_square(original, recipe.alpha != Alpha::Opaque);
    let shaded = lit(maps, upright);
    let shown = |rgba: &[u8], size: u32| -> Vec<u8> {
        if upright {
            flipped(rgba, size)
        } else {
            rgba.to_vec()
        }
    };
    // A keyed or graded remake is drawn over the sheet's background, as its
    // original is; the lit preview takes the albedo's alpha.
    let (albedo, shaded) = if recipe.alpha == Alpha::Opaque {
        (maps.albedo.clone(), shaded)
    } else {
        let with_alpha: Vec<u8> = shaded
            .chunks_exact(4)
            .zip(maps.albedo.chunks_exact(4))
            .flat_map(|(s, a)| [s[0], s[1], s[2], a[3]])
            .collect();
        (over_background(&maps.albedo), over_background(&with_alpha))
    };
    let square = shown(&square, side);
    let albedo = shown(&albedo, n);
    let shaded = shown(&shaded, n);
    let traced = traced.map(|t| shown(&t, PANEL));
    let normal = shown(&maps.normal, n);
    let orm = shown(&maps.orm, n);
    let glow = shown(&held(maps), n);
    let night = at_night(&shaded, &glow);
    let row = PAD + TITLE_H;
    let mut panels: Vec<(&str, &[u8], u32)> = vec![
        ("ORIGINAL, NEAREST", &square, side),
        ("REMAKE ALBEDO", &albedo, n),
        (
            if recipe.windows.is_some() {
                "NORMAL RGB (+Y) - ALPHA MASK"
            } else {
                "NORMAL (+Y)"
            },
            &normal,
            n,
        ),
        ("ORM", &orm, n),
        (
            if recipe.windows.is_some() {
                "DAY PAINT - GLASS IN CLIENT"
            } else {
                "REMAKE LIT FROM UPPER LEFT"
            },
            &shaded,
            n,
        ),
    ];
    if let Some(traced) = &traced {
        panels.insert(1, ("STRUCTURE TRACED", traced, PANEL));
    }
    if lights {
        panels.push(("LIGHT HELD (ORM ALPHA)", &glow, n));
        panels.push((
            if recipe.windows.is_some() {
                "GENERIC 1/5 LIGHT - NOT MISSION"
            } else {
                "LIT AT NIGHT, LIGHT HELD"
            },
            &night,
            n,
        ));
    }
    for (i, (label, rgba, size)) in panels.iter().enumerate() {
        let x = PAD + i as u32 * (PANEL + GAP);
        canvas.text(x, row, label, LABEL_SCALE);
        canvas.image(x, row + LABEL_H, rgba, *size, PANEL);
    }
    let row = row + LABEL_H + PANEL + GAP;
    let big = 3 * TILE;
    canvas.text(PAD, row, "ORIGINAL 3X3", LABEL_SCALE);
    canvas.tiled(PAD, row + LABEL_H, &square, side, TILE);
    let x = PAD + big + GAP;
    canvas.text(x, row, "REMAKE 3X3 (LIT)", LABEL_SCALE);
    canvas.tiled(x, row + LABEL_H, &shaded, n, TILE);
    let x = x + big + GAP;
    let crop_side = PANEL.min(n);
    // A structured remake is cropped at its centre, where its layout is.
    let (at, label) = if recipe.structure.is_some() {
        ((n - crop_side) / 2, "CENTRE")
    } else {
        (0, "TOP LEFT")
    };
    canvas.text(
        x,
        row,
        &format!("REMAKE 1:1, {label} {crop_side}X{crop_side}"),
        LABEL_SCALE,
    );
    canvas.blit(
        x,
        row + LABEL_H,
        &crop(&albedo, n, at, crop_side),
        crop_side,
        crop_side,
    );
    canvas.text(
        x,
        row + LABEL_H + crop_side + 8,
        &format!("COLOUR {} SEED {}", recipe.colour, recipe.seed),
        LABEL_SCALE,
    );
    canvas.0
}

type Thumb = (String, (u32, Vec<u8>), Vec<u8>);

fn write_overview(output: &Path, thumbs: &[Thumb]) -> std::io::Result<Vec<String>> {
    let cell_w = 2 * THUMB + 6;
    let cell_h = THUMB + LABEL_H;
    let per_page = (OVERVIEW_COLUMNS * OVERVIEW_ROWS) as usize;
    let pages = thumbs.len().div_ceil(per_page);
    let mut files = Vec::new();
    for (page, chunk) in thumbs.chunks(per_page).enumerate() {
        let rows = (chunk.len() as u32).div_ceil(OVERVIEW_COLUMNS);
        let width = PAD * 2 + OVERVIEW_COLUMNS * cell_w + (OVERVIEW_COLUMNS - 1) * GAP;
        let height = PAD * 2 + TITLE_H + rows * cell_h + rows.saturating_sub(1) * GAP;
        let mut canvas = Canvas::new(width, height);
        canvas.text(
            PAD,
            PAD,
            &format!(
                "T3 ORIGINAL (LEFT) AND REMAKE (RIGHT) - PAGE {} OF {pages}",
                page + 1
            ),
            TITLE_SCALE,
        );
        for (i, (name, (side, square), remake)) in chunk.iter().enumerate() {
            let (column, row) = (i as u32 % OVERVIEW_COLUMNS, i as u32 / OVERVIEW_COLUMNS);
            let x = PAD + column * (cell_w + GAP);
            let y = PAD + TITLE_H + row * (cell_h + GAP);
            canvas.image(x, y, square, *side, THUMB);
            canvas.blit(x + THUMB + 6, y, remake, THUMB, THUMB);
            canvas.text(x, y + THUMB + 6, name, LABEL_SCALE);
        }
        let file = format!("sheets/overview_{:02}.png", page + 1);
        fs::write(
            output.join(&file),
            mercs_render::png::encode_rgba(canvas.0.width, canvas.0.height, &canvas.0.pixels),
        )?;
        files.push(file);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_averages_and_growing_repeats() {
        let rgba: Vec<u8> = [[0u8, 0, 0, 255], [255, 255, 255, 255]]
            .iter()
            .cycle()
            .take(16)
            .flatten()
            .copied()
            .collect();
        // 4 by 4 of alternating columns, halved: every texel the mean.
        let half = shrink(&rgba, 4, 2);
        assert!(half.chunks_exact(4).all(|t| t[0] == 128 && t[3] == 255));
        let grown = shrink(&rgba, 4, 8);
        assert_eq!(grown.len(), 8 * 8 * 4);
        assert_eq!(&grown[..8], &[0, 0, 0, 255, 0, 0, 0, 255]);
    }

    /// Every committed recipe finds its original in the archive by key, with
    /// the families table's size, and makes seamless maps from it; with the
    /// original given, as the client will give it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn every_committed_recipe_finds_its_original_and_makes_maps() {
        let Ok(path) = std::env::var("MERCS_PRJ") else {
            return;
        };
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("MERCS_PRJ {path:?}: {e}"));
        let (images, pixels) = walk::images(&bytes).expect("CEL group");
        let rows = families::table().unwrap();
        let recipes = recipes::committed().unwrap();
        // One recipe per row of every family that has recipes at all, but
        // the facade rows ROOF1 to ROOF6, which wait on how the original
        // presents them (`mercs_texgen::recipes`' facade test).
        let roofs = ["ROOF1", "ROOF2", "ROOF3", "ROOF4", "ROOF5", "ROOF6"];
        let made: BTreeSet<&str> = recipes.iter().map(|r| r.family.as_str()).collect();
        let wanted = rows
            .iter()
            .filter(|row| made.contains(row.family.slug()) && !roofs.contains(&row.name()))
            .count();
        assert_eq!(recipes.len(), wanted);
        for recipe in &recipes {
            let key = recipe.texture_key();
            let record = images
                .values()
                .find(|record| record.key == Some(key))
                .unwrap_or_else(|| panic!("{}: no image has key {key}", recipe.name()));
            let row = rows.iter().find(|row| row.key == key).unwrap();
            assert_eq!((record.width, record.height), (row.width, row.height));
            let original = Original {
                width: record.width,
                height: record.height,
                rgba: &pixels[&record.id],
            };
            let Some(structure) = &recipe.structure else {
                // A made thing's shapes alias below about 96 texels (see
                // `mercs_texgen::recipes`' seam test).
                let n = if recipe.family == "ground" { 64 } else { 96 };
                let maps = generate(recipe, n, Some(original)).unwrap();
                for map in [&maps.albedo, &maps.normal, &maps.orm] {
                    assert!(
                        seams(map, n as usize).iter().all(Seam::is_seamless),
                        "{}",
                        recipe.name()
                    );
                }
                continue;
            };
            // A layout traced from the original keeps the original's edges (a
            // door that meets the ground at the tile's edge), and its shading
            // is the original's own luminance. So a structured remake is made
            // without the shading, and held seamless wherever its layout runs
            // on across the wrap: over the pairs of texels inside one region,
            // clear of its edges and their bevels. At 256, where materials
            // built at real-world size (a brick course is a few centimetres)
            // resolve rather than alias.
            let n = 256;
            let mut unshaded = recipe.clone();
            for region in &mut unshaded.structure.as_mut().unwrap().regions {
                region.shade = 0.0;
            }
            let maps = generate(&unshaded, n, Some(original)).unwrap();
            let map = mercs_texgen::structure::trace(
                structure,
                &original,
                recipe.alpha != Alpha::Opaque,
                recipe.tiles,
                n,
            );
            let clear = 2.5 / 64.0 + structure.bevel;
            let regions: Vec<u8> = map
                .region
                .iter()
                .zip(&map.border)
                .map(|(r, b)| if *b >= clear { *r } else { u8::MAX })
                .collect();
            for map in [&maps.albedo, &maps.normal, &maps.orm] {
                let seams = seams_within_regions(map, &regions, n as usize);
                assert!(
                    seams.iter().all(Seam::is_seamless),
                    "{}: {seams:?}",
                    recipe.name()
                );
            }
        }
    }

    /// [`seams`], counting only the pairs of neighbouring texels that lie in
    /// one structure region (`u8::MAX` marks a texel left out).
    fn seams_within_regions(map: &[u8], regions: &[u8], n: usize) -> [Seam; 2] {
        let texel = |x: usize, y: usize| &map[(y * n + x) * 4..(y * n + x) * 4 + 3];
        let line = |a: usize, b: usize, across_columns: bool| -> Option<f64> {
            let (mut sum, mut count) = (0u64, 0u64);
            for i in 0..n {
                let ((ax, ay), (bx, by)) = if across_columns {
                    ((a, i), (b, i))
                } else {
                    ((i, a), (i, b))
                };
                let region = regions[ay * n + ax];
                if region == u8::MAX || region != regions[by * n + bx] {
                    continue;
                }
                sum += texel(ax, ay)
                    .iter()
                    .zip(texel(bx, by))
                    .map(|(p, q)| u64::from(p.abs_diff(*q)))
                    .sum::<u64>();
                count += 3;
            }
            (count >= n as u64).then(|| sum as f64 / count as f64)
        };
        [true, false].map(|across_columns| {
            let interior: Vec<f64> = (0..n - 1)
                .filter_map(|i| line(i, i + 1, across_columns))
                .collect();
            Seam {
                wrap: line(n - 1, 0, across_columns).unwrap_or(0.0),
                interior_mean: interior.iter().sum::<f64>() / interior.len().max(1) as f64,
                interior_max: interior.iter().copied().fold(0.0, f64::max),
            }
        })
    }

    #[test]
    fn percentiles_follow_luminance() {
        let rgba: Vec<u8> = (0..100u8).flat_map(|i| [i, i, i, 255]).collect();
        let p = percentile_colours(&rgba, &[0.1, 0.5, 0.9]);
        assert!(p[0][0] < p[1][0] && p[1][0] < p[2][0]);
        assert!((i32::from(p[1][0]) - 50).abs() <= 2);
    }
}
