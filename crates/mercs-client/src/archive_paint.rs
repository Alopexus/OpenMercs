//! **The remade Mechs' paint and metal on an archive Mech, by projection**
//! (the go-live plan's item 15, way 1; ADR 0265). The blend with the
//! `surface` tune is the default (his pick, ADR 0265's second amendment);
//! `MERCS_ARCHIVE_PAINT=archive` draws the archive's own paint as flown before.
//!
//! `MERCS_ARCHIVE_PAINT=projection` draws every archive Mech of a mission (a
//! chassis with feet and no remade package) through the remade Mechs' pipeline, with a
//! fragment stage of its own (`hardware/archive_paint.wgsl`'s `fs_archive`)
//! that calls the remade shader's own functions: the scheme's colours
//! (`paint_of` through `livery`), the light (`intensity`), the sun's highlight
//! off the paint and the metal (`highlight`), the glass, the battle wear and
//! the fog. What a remade Mech reads from its maps an archive Mech takes from
//! here, with no authoring per chassis:
//!
//! - **paint against bare metal from each face's class** ([`class_of`]): the
//!   original's camouflage remap repaints exactly the faces whose surface
//!   word's low byte is one of `mercs_formats::camo::REMAPPED_LOW_BYTES`
//!   (`camo::remap`, *seen*), so those are the paint; a windscreen part is
//!   glass; of the rest, a dark face is a joint and any other bare metal;
//! - **metal and roughness a constant a class** ([`SURFACE`]), the means the
//!   Catapult's and the Atlas's atlases hold for those materials;
//! - **the camouflage's fields by projection in the Mech's own space**: the
//!   fields `tools/remake/material.py` bakes for a remade Mech (the stripes,
//!   the two blotch fields), evaluated in the shader at the fragment's place
//!   in the rest pose, so the pattern rides each part as it moves; the plate
//!   field is a face's own random value, as a remade plate's is its own.
//!
//! Each face is held as its own corners (a flat normal, no smoothing), its
//! colour, surface and class in a strip of texels its `uv.x` indexes, and
//! its plate value in its `uv.y`.

use crate::remake::{self, Package, Part};
use mercs_assets::chassis_model::ChassisModel;
use mercs_render::raster::Face;
use mercs_render::texture::Texture;
use std::collections::BTreeMap;

/// **The lever.** Unset (or blank) the default: the blend with the
/// `surface` tune, his pick of 2026-12-10 (ADR 0265's second amendment).
/// [`ARCHIVE`] (or `off`, or any word that is none of these) the archive's
/// own paint, as every build drew it before; [`PROJECTION`] and [`BLEND`]
/// the trials as he flew them.
pub const LEVER: &str = "MERCS_ARCHIVE_PAINT";
/// The archive's own paint and model: the flown look before the default.
pub const ARCHIVE: &str = "archive";
pub const PROJECTION: &str = "projection";
/// **The projection with the archive's own material laid into it** (ADR
/// 0265's amendment, 2026-12-09): the projection's paint and metal, the
/// archive face's own picture (its texture at the fragment, or its flat
/// shade) multiplied into the paint's albedo relative to its class's mean,
/// and every face that is not paint drawn with its own picture.
pub const BLEND: &str = "blend";

/// **How the blend lays the archive's material in** (`MERCS_ARCHIVE_PAINT_TUNE`,
/// read under the blend): the plain multiply he named, and two variants the
/// census suggested. Under `blend` named, none is the multiply (index 0), as
/// he flew it; under the lever unset, none is [`DEFAULT_TUNE`].
pub const TUNE_LEVER: &str = "MERCS_ARCHIVE_PAINT_TUNE";
pub const TUNES: [&str; 3] = ["multiply", "fine", "surface"];
/// The default's tune: `surface` (his pick, checklist 9, 2026-12-10).
pub const DEFAULT_TUNE: usize = 2;

/// Whether the lever is unset or blank: the default.
fn unset(word: Option<&str>) -> bool {
    word.is_none_or(|w| w.trim().is_empty())
}

/// Whether the lever asks for the archive Mechs in the remade paint (the
/// default, the projection or the blend): its word, without case.
#[must_use]
pub fn chosen_from(word: Option<&str>) -> bool {
    unset(word)
        || word.is_some_and(|w| {
            w.trim().eq_ignore_ascii_case(PROJECTION) || w.trim().eq_ignore_ascii_case(BLEND)
        })
}

/// Whether the lever's word is the blend's, or unset (the default is the blend).
#[must_use]
pub fn blend_from(word: Option<&str>) -> bool {
    unset(word) || word.is_some_and(|w| w.trim().eq_ignore_ascii_case(BLEND))
}

/// The tune's index in [`TUNES`] from its word, without case; for none or
/// a word that is none of them, [`DEFAULT_TUNE`] under the lever unset and
/// the plain multiply under `blend` named.
#[must_use]
pub fn tune_from(paint: Option<&str>, word: Option<&str>) -> usize {
    word.and_then(|w| TUNES.iter().position(|t| w.trim().eq_ignore_ascii_case(t)))
        .unwrap_or(if unset(paint) { DEFAULT_TUNE } else { 0 })
}

/// [`chosen_from`] on the environment, said once.
pub fn chosen() -> bool {
    // A test reads the lever each time: one that pins the archive's own
    // paint (the stand-in's eyes) shares its process with tests that do not.
    if cfg!(test) {
        return chosen_from(std::env::var(LEVER).ok().as_deref());
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let word = std::env::var(LEVER).ok();
        let on = chosen_from(word.as_deref());
        if !on {
            println!(
                "archive paint ({LEVER}={:?}): every archive Mech in the archive's own paint, as flown before ADR 0265's default",
                word.as_deref().unwrap_or_default()
            );
        }
        if on && !blend_from(word.as_deref()) {
            println!(
                "archive paint ({LEVER}=projection): every archive Mech wears the remade paint and metal by projection (ADR 0265, a trial)"
            );
        }
        on
    })
}

/// **The blend's tune**, where the lever asks for the blend; said once.
pub fn blend() -> Option<usize> {
    // As [`chosen`]: a test reads the levers each time.
    if cfg!(test) {
        let paint = std::env::var(LEVER).ok();
        let word = std::env::var(TUNE_LEVER).ok();
        return blend_from(paint.as_deref()).then(|| tune_from(paint.as_deref(), word.as_deref()));
    }
    static TUNE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *TUNE.get_or_init(|| {
        let paint = std::env::var(LEVER).ok();
        if !blend_from(paint.as_deref()) {
            return None;
        }
        let word = std::env::var(TUNE_LEVER).ok();
        let tune = tune_from(paint.as_deref(), word.as_deref());
        if word.as_deref().is_some_and(|w| {
            !w.trim().is_empty() && !TUNES.iter().any(|t| w.trim().eq_ignore_ascii_case(t))
        }) {
            println!(
                "archive paint: {TUNE_LEVER}={word:?} is none of {TUNES:?}; {}",
                TUNES[tune]
            );
        }
        if unset(paint.as_deref()) {
            println!(
                "archive paint (the default, {TUNE_LEVER}={}): every archive Mech wears the remade paint with its own material laid in (ADR 0265's second amendment; {LEVER}={ARCHIVE} for the archive's own)",
                TUNES[tune]
            );
        } else {
            println!(
                "archive paint ({LEVER}=blend, {TUNE_LEVER}={}): every archive Mech wears the remade paint and metal by projection with its own material laid in (ADR 0265's amendment, a trial)",
                TUNES[tune]
            );
        }
        Some(tune)
    })
}

/// A face's material, from its surface word and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// A channel the camouflage remap repaints: the scheme's paint.
    Paint,
    /// Bare metal: every other face but the dark ones and the glass.
    Metal,
    /// The dark faces: joints, vents, the gaps between plates.
    Joint,
    /// A windscreen part's faces.
    Glass,
}

/// **The surface a class wears**: the ambient occlusion, the roughness and
/// the metal, as `orm.png` holds them. The means of the Catapult's atlas
/// (and the Atlas's within 0.02 but the joints' roughness) over its texels of
/// each kind: the paint mask's (0.80, 0.59, 0.015), bare metal's, mask off
/// and metal over a half (0.71, 0.45, 0.78), and the joints', mask off,
/// metal under a half and darker than 0.03 linear (0.45, 0.74, 0.06).
/// Measured 2026-12-09 (`measure_orm.py` in the lane's scratch). Glass is
/// shaded by the glass's own law and reads none of it.
pub const SURFACE: [(Class, [f32; 3]); 4] = [
    (Class::Paint, [0.80, 0.59, 0.015]),
    (Class::Metal, [0.71, 0.45, 0.78]),
    (Class::Joint, [0.45, 0.74, 0.06]),
    (Class::Glass, [1.0, 0.06, 0.0]),
];

/// A face darker than this, its colour's luminance in linear light, is a
/// joint: the remade atlases' joints stand under 0.03 and their bare metal
/// about 0.09; the archive's palette is lighter, so the line is drawn at the
/// darkest of its greys.
pub const JOINT_LUMINANCE: f32 = 0.035;

/// Each plate's paint up to this much lighter or darker than the next, as
/// `material.py`'s `PLATE_TINT` paints a remade Mech's.
pub const PLATE_TINT: f32 = 0.10;

/// The strip's width in texels: a face a texel.
pub const ROW: u32 = 256;

/// **The class of a face**: its surface word, whether its part is a
/// windscreen, and its colour as the archive draws it, linear.
#[must_use]
pub fn class_of(word: u16, glass: bool, colour: [f32; 3]) -> Class {
    if glass {
        return Class::Glass;
    }
    let low = (word & 0xFF) as u8;
    if mercs_formats::camo::REMAPPED_LOW_BYTES.contains(&low) {
        return Class::Paint;
    }
    let luminance = 0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2];
    if luminance < JOINT_LUMINANCE {
        Class::Joint
    } else {
        Class::Metal
    }
}

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// A face's plate value, 0 to 1, from its index: an integer hash.
fn plate(index: u32) -> f32 {
    let mut h = index.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// A bound face's colour as the archive draws it, linear: its image's mean
/// where it has one, its flat colour otherwise.
fn colour_of(face: &Face, images: &[Texture], means: &mut BTreeMap<usize, [f32; 3]>) -> [f32; 3] {
    let flat = face.albedo.map(linear);
    let Some(index) = face.image else {
        return flat;
    };
    *means.entry(index).or_insert_with(|| {
        let Some(image) = images.get(index) else {
            return flat;
        };
        let count = image.texels.len().max(1) as f32;
        let mut sum = [0f32; 3];
        for t in &image.texels {
            for (c, s) in sum.iter_mut().enumerate() {
                *s += linear(t[c]);
            }
        }
        sum.map(|s| s / count)
    })
}

/// How many faces of each class a chassis has: paint, metal, joints, glass.
pub type Census = [usize; 4];

/// The atlas the blend's archive pictures are packed in: this wide, each
/// placed at a multiple of [`ATLAS_ALIGN`] so its first mip levels stay its own.
pub const ATLAS_WIDTH: u32 = 1024;
pub const ATLAS_ALIGN: u32 = 16;
/// The blend's paint strip's `g` for a decal's face (the team ramp's
/// channel): the draw's insignia, or its own picture, laid over the paint
/// by its key (`fs_archive_blend`).
pub const DECAL: u8 = 4;

/// **The archive's pictures a chassis's faces name, packed in one atlas**
/// (shelves, tallest first): each image's place `[x, y, w, h]` by its index.
fn atlas_of(used: &[usize], images: &[Texture]) -> (image::RgbaImage, BTreeMap<usize, [u32; 4]>) {
    let mut order: Vec<usize> = used
        .iter()
        .copied()
        .filter(|&i| images.get(i).is_some_and(|t| t.width > 0 && t.height > 0))
        .collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(images[i].height), i));
    order.dedup();
    let up = |v: u32| v.div_ceil(ATLAS_ALIGN) * ATLAS_ALIGN;
    let mut places = BTreeMap::new();
    let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
    for &i in &order {
        let (w, h) = (
            u32::from(images[i].width).min(ATLAS_WIDTH),
            u32::from(images[i].height).min(ATLAS_WIDTH),
        );
        if x + w > ATLAS_WIDTH {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        places.insert(i, [x, y, w, h]);
        x += up(w);
        shelf = shelf.max(up(h));
    }
    let height = (y + shelf).max(1);
    let mut atlas = image::RgbaImage::new(ATLAS_WIDTH, height);
    for (&i, &[x0, y0, w, h]) in &places {
        let t = &images[i];
        // The census: an opaque picture's alpha is 0 throughout; a keyed one
        // (the decal's logo, the canopy's cloud sheet) holds its key there.
        let keyed = t.texels.iter().any(|c| c[3] > 0);
        for yy in 0..h {
            for xx in 0..w {
                let c = t.texels[(yy * u32::from(t.width) + xx) as usize];
                let a = if keyed { c[3] } else { 255 };
                atlas.put_pixel(x0 + xx, y0 + yy, image::Rgba([c[0], c[1], c[2], a]));
            }
        }
    }
    (atlas, places)
}

/// **The census of an archive chassis's material** (the blend's first
/// question): over its faces, how many carry a picture and how many a flat
/// colour, by class, and each picture's size and how many faces name it.
#[must_use]
pub fn material_census(
    name: &str,
    model: &ChassisModel,
    bound: &[Face],
    images: &[Texture],
) -> String {
    let mut means = BTreeMap::new();
    // [paint, metal, joint, glass, decal] x [textured, flat]
    let mut counts = [[0usize; 2]; 5];
    let mut pictures: BTreeMap<usize, (usize, u16)> = BTreeMap::new();
    let mut flat_lum: Vec<f32> = Vec::new();
    for (index, (name_of, node)) in model.part_names.iter().zip(&model.part_nodes).enumerate() {
        let _ = index;
        let glass = name_of.ends_with("WINSH");
        for f in node.faces.clone() {
            let (Some(source), Some(face)) = (model.faces.get(f), bound.get(f)) else {
                continue;
            };
            let colour = colour_of(face, images, &mut means);
            let class = class_of(source.surface_word, glass, colour);
            let decal =
                (source.surface_word & 0xFF) as u8 == mercs_formats::camo::TEAM_RAMP_LOW_BYTE;
            let row = if decal { 4 } else { class as usize };
            counts[row][usize::from(face.image.is_none())] += 1;
            match face.image {
                Some(i) => {
                    let e = pictures.entry(i).or_insert((0, source.surface_word & 0xFF));
                    e.0 += 1;
                }
                None => flat_lum.push(0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2]),
            }
        }
    }
    let said: Vec<String> = pictures
        .iter()
        .map(|(i, (n, low))| {
            let t = &images[*i];
            let m = means.get(i).copied().unwrap_or([0.0; 3]);
            format!(
                "#{i} {}x{} ch{low:02x} {n}f lum{:.3}",
                t.width,
                t.height,
                0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2]
            )
        })
        .collect();
    format!(
        "archive material census: {name}: faces {}; textured/flat paint {}/{}, metal {}/{}, joints {}/{}, glass {}/{}, decal {}/{}; flat faces' luminance {:?}; pictures {}: {}",
        model.faces.len(),
        counts[0][0],
        counts[0][1],
        counts[1][0],
        counts[1][1],
        counts[2][0],
        counts[2][1],
        counts[3][0],
        counts[3][1],
        counts[4][0],
        counts[4][1],
        flat_lum
            .iter()
            .map(|v| (v * 1000.0).round() / 1000.0)
            .collect::<Vec<_>>(),
        pictures.len(),
        said.join(", ")
    )
}

/// **The census over every archive chassis with feet and no remade package**
/// (`MERCS_ARCHIVE_PAINT_CENSUS=<folder>`): a line a chassis into
/// `census.txt` there, and each picture they name as `image-<index>.png`.
pub fn census_all(
    folder: &str,
    bytes: &[u8],
    place: mercs_assets::chassis_model::RootPlace,
    bind: &dyn Fn(&mercs_assets::chassis_model::ChassisFace) -> Face,
    images: &[Texture],
) {
    let _ = std::fs::create_dir_all(folder);
    let mut lines = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut stems: Vec<&str> = mercs_campaign::catalog::CHASSIS
        .iter()
        .map(|c| c.stem)
        .collect();
    stems.sort_unstable();
    stems.dedup();
    for stem in stems {
        let model = mercs_assets::chassis_model::geometry_placed(
            bytes,
            stem,
            mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
            place,
        );
        if model.faces.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        if remake::package(stem, &model).is_ok() {
            lines.push(format!("archive material census: {stem}: remade, left out"));
            continue;
        }
        let bound: Vec<Face> = model.faces.iter().map(bind).collect();
        lines.push(material_census(stem, &model, &bound, images));
        for face in &bound {
            if let Some(i) = face.image
                && seen.insert(i)
                && let Some(t) = images.get(i)
            {
                let mut out = image::RgbaImage::new(u32::from(t.width), u32::from(t.height));
                for (p, c) in out.pixels_mut().zip(&t.texels) {
                    *p = image::Rgba(*c);
                }
                let _ = out.save(format!("{folder}/image-{i}.png"));
            }
        }
    }
    let _ = std::fs::write(format!("{folder}/census.txt"), lines.join("\n") + "\n");
    println!(
        "archive material census: {} chassis into {folder}",
        lines.len()
    );
}

/// **An archive chassis as a package**: its parts at rest as the archive
/// holds them, turned into the frame a remade package's parts are placed in, a face
/// its own corners, and the strip maps [`class_of`] fills. `bound` is the
/// chassis's faces as the archive binds them, in `model.faces`' order.
///
/// **Under the blend** (`blend`) the package carries more, read only by
/// `fs_archive_blend`: each corner's archive texels (normalised, in image
/// repeats) in its `uv`, its face's index in its normal's length (one more
/// than the index), the archive's pictures in an atlas in the `camo` slot,
/// each face's place in it in the `number` slot (two texels a face), its
/// class's mean colour and its own in the `insignia` slot (two texels a
/// face), and its plate value and whether it has a picture in the paint
/// strip's `b` and `a`. Off, the package is the projection's to the byte.
#[must_use]
pub fn package(
    model: &ChassisModel,
    bound: &[Face],
    images: &[Texture],
    blend: bool,
) -> Option<(Package, Census)> {
    // A Mech: a chassis with feet, not a vehicle, a turret or a DropShip.
    if bound.len() != model.faces.len() || model.faces.is_empty() || model.foot_parts().is_empty() {
        return None;
    }
    let count = model.faces.len() as u32;
    let rows = count.div_ceil(ROW);
    let mut albedo = image::RgbaImage::new(ROW, rows);
    let mut orm = image::RgbaImage::new(ROW, rows);
    let mut paint = image::RgbaImage::new(ROW, rows);
    let mut means = BTreeMap::new();
    let mut census = [0usize; 4];
    let mut parts = Vec::new();
    // The blend's: each class's mean colour over its faces, the atlas, and
    // the two strips of two texels a face.
    let mut class_means = [[0f32; 3]; 4];
    let mut atlas = None;
    let mut places = BTreeMap::new();
    let mut rects = image::RgbaImage::new(1, 1);
    let mut colours = image::RgbaImage::new(1, 1);
    if blend {
        let mut sums = [[0f32; 4]; 4];
        for (name, node) in model.part_names.iter().zip(&model.part_nodes) {
            let glass = name.ends_with("WINSH");
            for f in node.faces.clone() {
                let (Some(source), Some(face)) = (model.faces.get(f), bound.get(f)) else {
                    continue;
                };
                let colour = colour_of(face, images, &mut means);
                let class = class_of(source.surface_word, glass, colour) as usize;
                for c in 0..3 {
                    sums[class][c] += colour[c];
                }
                sums[class][3] += 1.0;
            }
        }
        for (mean, sum) in class_means.iter_mut().zip(&sums) {
            *mean = [0, 1, 2].map(|c| sum[c] / sum[3].max(1.0));
        }
        let used: Vec<usize> = bound.iter().filter_map(|f| f.image).collect();
        let (picture, placed) = atlas_of(&used, images);
        atlas = Some(picture);
        places = placed;
        // Three bands: the pictures' places, then the baked fields' places
        // and their `uv` origin and scale (`bake_fields`).
        rects = image::RgbaImage::new(ROW * 2, rows * 3);
        colours = image::RgbaImage::new(ROW * 2, rows);
    }
    let mut to_bake: Vec<bake::Face> = Vec::new();
    for (index, (name, node)) in model.part_names.iter().zip(&model.part_nodes).enumerate() {
        let glass = name.ends_with("WINSH");
        let mut part = Part {
            index,
            section: model.part_sections.get(index).copied().flatten(),
            glass,
            cockpit: false,
            barrel: None,
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
        };
        for f in node.faces.clone() {
            let (Some(source), Some(face)) = (model.faces.get(f), bound.get(f)) else {
                continue;
            };
            let corners: Vec<[f32; 3]> = source.corners
                [..source.corner_count.min(source.corners.len())]
                .iter()
                .map(|v| [v.x, v.y, v.z])
                .collect();
            if corners.len() < 3 {
                continue;
            }
            let [a, b, c] = source
                .normal_corners
                .map(|i| corners[(i as usize).min(corners.len() - 1)]);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length <= 0.0 || !length.is_finite() {
                continue;
            }
            let normal = n.map(|v| v / length);
            let colour = colour_of(face, images, &mut means);
            let class = class_of(source.surface_word, glass, colour);
            census[class as usize] += 1;
            let value = plate(f as u32);
            let (x, y) = (f as u32 % ROW, f as u32 / ROW);
            let lit = match class {
                Class::Paint => [remake::PAINT * (1.0 + PLATE_TINT * (2.0 * value - 1.0)); 3],
                _ => colour,
            };
            albedo.put_pixel(
                x,
                y,
                image::Rgba([encoded(lit[0]), encoded(lit[1]), encoded(lit[2]), 255]),
            );
            // Under the blend a decal's face (the team ramp's channel) keeps
            // its picture and wears the paint's surface, not bare metal's.
            let decal = blend
                && (source.surface_word & 0xFF) as u8 == mercs_formats::camo::TEAM_RAMP_LOW_BYTE;
            let surface = SURFACE
                .iter()
                .find(|(k, _)| *k == if decal { Class::Paint } else { class })
                .map_or([1.0, 0.5, 0.0], |s| s.1);
            let [o, r, m] = surface.map(|v| (v * 255.0).round() as u8);
            orm.put_pixel(x, y, image::Rgba([o, r, m, 255]));
            let mask = if class == Class::Paint { 255 } else { 0 };
            // The blend's: each corner's texels in image repeats, as the
            // archive's own draw normalises them.
            let mut texels = vec![[0f32; 2]; corners.len()];
            if blend {
                let place = face
                    .image
                    .and_then(|i| Some((places.get(&i)?, images.get(i)?)));
                paint.put_pixel(
                    x,
                    y,
                    image::Rgba([
                        mask,
                        // A decal's face is told apart by a fifth value.
                        if decal { DECAL } else { class as u8 },
                        (value * 255.0).round() as u8,
                        if place.is_some() { 255 } else { 0 },
                    ]),
                );
                if let Some((&[px, py, pw, ph], texture)) = place {
                    let mut pairs: Vec<[f32; 2]> =
                        face.texels[..face.corners.min(corners.len())].to_vec();
                    pairs.resize(corners.len(), [0.0; 2]);
                    mercs_render::texture::normalise_face(
                        texture,
                        face.channel,
                        mercs_render::texture::SkyAnimation::default(),
                        &mut pairs,
                    );
                    texels = pairs;
                    let b = |v: u32| [(v & 0xFF) as u8, (v >> 8) as u8];
                    let ([x0, x1], [y0, y1]) = (b(px), b(py));
                    let ([w0, w1], [h0, h1]) = (b(pw), b(ph));
                    rects.put_pixel(x * 2, y, image::Rgba([x0, x1, y0, y1]));
                    rects.put_pixel(x * 2 + 1, y, image::Rgba([w0, w1, h0, h1]));
                }
                let mean = class_means[class as usize].map(encoded);
                colours.put_pixel(x * 2, y, image::Rgba([mean[0], mean[1], mean[2], 255]));
                let own = colour.map(encoded);
                colours.put_pixel(x * 2 + 1, y, image::Rgba([own[0], own[1], own[2], 255]));
            } else {
                paint.put_pixel(x, y, image::Rgba([mask, class as u8, 0, 255]));
            }
            // The blend's face index in the normal's length.
            let length = if blend { f as f32 + 1.0 } else { 1.0 };
            if blend {
                // The corners as the vertex stage takes them (`model_of`
                // turns the package's back to the archive's axes).
                to_bake.push(bake::Face {
                    index: f,
                    corners: corners.clone(),
                });
            }
            let first = part.positions.len() as u32;
            for (k, p) in corners.iter().enumerate() {
                // The archive's faces are in its model axes, which a
                // mission draws in; a package's parts are in the preview's,
                // turned about `y`, which `model_of` turns back. Held as the
                // archive's, the Mech stood turned about its feet and its
                // limbs swung about pivots on its other side (the first
                // stills, 2026-12-09).
                part.positions.push([-p[0], p[1], -p[2]]);
                part.normals
                    .push([-normal[0] * length, normal[1] * length, -normal[2] * length]);
                part.uvs
                    .push(if blend { texels[k] } else { [f as f32, value] });
            }
            for k in 1..corners.len() as u32 - 1 {
                part.indices.extend([first, first + k, first + k + 1]);
            }
        }
        if !part.indices.is_empty() {
            parts.push(part);
        }
    }
    if parts.is_empty() {
        return None;
    }
    // The blend's fields baked (ADR 0265's second amendment), with the hull
    // and the height `remake_mission::Mission::load` gives the draw.
    if blend && let Some(pictures) = atlas.take() {
        let started = std::time::Instant::now();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in parts.iter().flat_map(|part| &part.positions) {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let height = (hi[1] - lo[1]).max(1.0);
        let hull = [(lo[0] + hi[0]) * 0.5, -(lo[2] + hi[2]) * 0.5, lo[1]];
        let to_q = move |p: [f32; 3]| {
            [
                (-p[0] - hull[0]) * 0.01,
                (p[2] - hull[1]) * 0.01,
                (p[1] - hull[2]) * 0.01,
            ]
            .map(|v| v * 100.0 / height)
        };
        for face in &mut to_bake {
            face.corners = face.corners.iter().map(|p| to_q(*p)).collect();
        }
        match bake_fields(&to_bake, &pictures, &mut rects, rows) {
            Some((grown, side)) => {
                println!(
                    "archive paint: the fields baked for {} faces in {:.0} ms, a texel {:.4} of the height, atlas {}x{}",
                    to_bake.len(),
                    started.elapsed().as_secs_f64() * 1e3,
                    side,
                    grown.width(),
                    grown.height()
                );
                atlas = Some(grown);
            }
            None => {
                println!("archive paint: the fields not baked (no room in the atlas): none drawn");
                return None;
            }
        }
    }
    let one = |rgba: [u8; 4]| image::RgbaImage::from_pixel(1, 1, image::Rgba(rgba));
    Some((
        Package {
            parts,
            moved: BTreeMap::new(),
            muzzles: BTreeMap::new(),
            barrels: Vec::new(),
            gait: BTreeMap::new(),
            albedo,
            albedo_dark: None,
            normal: one([128, 128, 255, 255]),
            orm,
            paint_mask: paint,
            camo: atlas.unwrap_or_else(|| one([128, 128, 128, 128])),
            number: if blend { rects } else { one([0, 0, 0, 0]) },
            insignia: if blend { colours } else { one([0, 0, 0, 0]) },
        },
        census,
    ))
}

/// **The camouflage's fields, baked** (ADR 0265's second amendment): the
/// blend's three noise fields (the stripes, the two blotches) evaluated once
/// at load where the shader evaluated them a fragment (`ap_fields`, fourteen
/// octaves of value noise: on the GTX 960 two thirds of the blend's cost),
/// into a rectangle a face in the pictures' atlas, below the pictures. A
/// flat face is projected along its normal's largest axis, so the fragment
/// finds its texel from the place it already has (`q`, the rest pose in Mech
/// heights) and the face's axis; the shader reads them bilinearly
/// (`ab_baked`).
mod bake {
    /// A texel's side, in Mech heights, where the atlas has room: the
    /// stripes' period (0.07 heights along their way) over fourteen texels.
    pub const TEXEL: f32 = 1.0 / 200.0;
    /// The most texels a face's rectangle has on a side (its margin in).
    pub const MOST: u32 = 160;
    /// A rectangle's origin is held in 4096ths of a height (within eight
    /// heights of the hull's foot), its scale in 16ths of a texel a height.
    pub const Q_STEP: f32 = 4096.0;
    pub const SCALE_STEP: f32 = 16.0;

    const STRIPE_PERIOD: f32 = 0.07;
    const STRIPE_DIRECTION: [f32; 3] = [0.35, 0.15, 1.0];
    const STRIPE_WARP: f32 = 1.2;
    const BLOTCH_SIZE: f32 = 0.11;
    const SPREAD_FOUR: f32 = 0.70;
    const SPREAD_THREE: f32 = 0.66;

    /// `archive_paint.wgsl`'s `ap_hash`, to the bit.
    fn hash(c: [i32; 3]) -> f32 {
        let mut h = (c[0] as u32).wrapping_mul(0x8da6_b343)
            ^ (c[1] as u32).wrapping_mul(0xd816_3841)
            ^ (c[2] as u32).wrapping_mul(0xcb1a_b31f);
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
        h ^= h >> 16;
        (h >> 8) as f32 / 16_777_216.0
    }

    fn mix(a: f32, b: f32, t: f32) -> f32 {
        a * (1.0 - t) + b * t
    }

    /// `ap_noise`.
    fn noise(p: [f32; 3]) -> f32 {
        let i = p.map(|v| v.floor() as i32);
        let f = [0, 1, 2].map(|k| p[k] - p[k].floor());
        let u = f.map(|v| v * v * (3.0 - 2.0 * v));
        let at = |dx: i32, dy: i32, dz: i32| hash([i[0] + dx, i[1] + dy, i[2] + dz]);
        let a = mix(
            mix(at(0, 0, 0), at(1, 0, 0), u[0]),
            mix(at(0, 1, 0), at(1, 1, 0), u[0]),
            u[1],
        );
        let b = mix(
            mix(at(0, 0, 1), at(1, 0, 1), u[0]),
            mix(at(0, 1, 1), at(1, 1, 1), u[0]),
            u[1],
        );
        mix(a, b, u[2])
    }

    /// `ap_field`.
    fn field(p: [f32; 3], octaves: u32, roughness: f32, spread: f32, seed: f32) -> f32 {
        let (mut sum, mut total, mut amplitude) = (0.0f32, 0.0f32, 1.0f32);
        let mut q = [p[0] + seed * 1.7, p[1] + seed * 3.1, p[2] + seed * 0.9];
        for _ in 0..octaves {
            sum += amplitude * noise(q);
            total += amplitude;
            amplitude *= roughness;
            q = q.map(|v| v * 2.0);
        }
        0.5 + (sum / total - 0.5) * spread
    }

    /// `ap_fields`' stripes and blotches at `q` (Mech heights, the bay's axes).
    pub fn fields(q: [f32; 3]) -> [f32; 3] {
        let along =
            (q[0] * STRIPE_DIRECTION[0] + q[1] * STRIPE_DIRECTION[1] + q[2] * STRIPE_DIRECTION[2])
                / STRIPE_PERIOD;
        let wander =
            (field(q.map(|v| v * 5.0), 3, 0.5, SPREAD_THREE, 13.0) - 0.5) * STRIPE_WARP * 2.0;
        // `6.28318531` in the shader: the same `f32`.
        let wave = ((along + wander) * std::f32::consts::TAU).sin();
        let ends = ((field(q.map(|v| v * 9.0), 3, 0.5, SPREAD_THREE, 17.0) - 0.22) / (0.45 - 0.22))
            .clamp(0.0, 1.0);
        let stripe = (0.5 + 0.5 * wave) * ends;
        let b = q.map(|v| v / BLOTCH_SIZE);
        [
            stripe,
            field(b, 4, 0.55, SPREAD_FOUR, 19.0),
            field(b, 4, 0.55, SPREAD_FOUR, 23.0),
        ]
    }

    /// A face to bake: its corners in the shader's `q` (Mech heights, the
    /// bay's axes, as `in.hull * 100 / height` gives a fragment).
    pub struct Face {
        pub index: usize,
        pub corners: Vec<[f32; 3]>,
    }

    /// A face's rectangle: its texels (RGB, the margin in) and what the
    /// shader needs to find a place in it.
    pub struct Baked {
        pub index: usize,
        pub size: [u32; 2],
        pub texels: Vec<[u8; 3]>,
        /// The rectangle's origin in the face's two axes, in [`Q_STEP`]ths
        /// of a height, biased by 32768.
        pub origin: [u16; 2],
        /// Texels a height, in [`SCALE_STEP`]ths.
        pub scale: u16,
        /// The axis the face is projected along (its normal's largest):
        /// 0 `x` (the rectangle over `y`, `z`), 1 `y` (over `x`, `z`), 2 `z`
        /// (over `x`, `y`).
        pub axis: u8,
    }

    /// The face's two axes for each axis it is projected along.
    pub const PLANES: [[usize; 2]; 3] = [[1, 2], [0, 2], [0, 1]];

    /// **One face baked**: projected along its normal's largest axis onto
    /// the other two, a texel `texel` heights on a side (or more, where the
    /// face is wider than [`MOST`] texels), each texel the fields at the
    /// face's own place over it. A face of no area takes its middle's value.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub fn face(face: &Face, texel: f32) -> Baked {
        let c = &face.corners;
        let n = c.len();
        let middle = c.iter().fold([0.0f32; 3], |s, p| {
            [
                s[0] + p[0] / n as f32,
                s[1] + p[1] / n as f32,
                s[2] + p[2] / n as f32,
            ]
        });
        // Newell's normal: the polygon's, whatever its winding.
        let mut normal = [0.0f32; 3];
        for (a, b) in c.iter().zip(c.iter().cycle().skip(1)) {
            normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
            normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
            normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let axis = (0..3)
            .max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))
            .unwrap_or(2);
        let [ua, va] = PLANES[axis];
        let degenerate = n < 3 || normal[axis].abs() < 1.0e-9;
        if degenerate {
            let v = fields(middle).map(quantised);
            return Baked {
                index: face.index,
                size: [3, 3],
                texels: vec![v; 9],
                origin: [32768, 32768],
                scale: 0,
                axis: axis as u8,
            };
        }
        let (lo, hi) = c
            .iter()
            .fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
                (
                    [lo[0].min(p[ua]), lo[1].min(p[va])],
                    [hi[0].max(p[ua]), hi[1].max(p[va])],
                )
            });
        let origin = lo.map(|v| (v * Q_STEP).floor() / Q_STEP);
        let span = [hi[0] - origin[0], hi[1] - origin[1]];
        let widest = span[0].max(span[1]).max(1.0e-6);
        let scale = (1.0 / texel).min((MOST - 3) as f32 / widest);
        let scale = ((scale * SCALE_STEP).floor().max(1.0) / SCALE_STEP).min(4095.0);
        let size = span.map(|s| (s * scale).ceil() as u32 + 3);
        let mut texels = Vec::with_capacity((size[0] * size[1]) as usize);
        let p0 = c[0];
        for j in 0..size[1] {
            for i in 0..size[0] {
                // Texel (i, j) holds the face's place over origin + (i - 1,
                // j - 1) / scale; the third axis from the face's plane.
                let (a, b) = (
                    origin[0] + (i as f32 - 1.0) / scale,
                    origin[1] + (j as f32 - 1.0) / scale,
                );
                let mut q = [0.0f32; 3];
                q[ua] = a;
                q[va] = b;
                q[axis] = p0[axis]
                    - (normal[ua] * (a - p0[ua]) + normal[va] * (b - p0[va])) / normal[axis];
                texels.push(fields(q).map(quantised));
            }
        }
        Baked {
            index: face.index,
            size,
            texels,
            origin: origin.map(|o| ((o * Q_STEP).round() + 32768.0).clamp(0.0, 65535.0) as u16),
            scale: (scale * SCALE_STEP).round() as u16,
            axis: axis as u8,
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn quantised(v: f32) -> u8 {
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

/// **The blend's fields baked into the atlas** (ADR 0265's second
/// amendment): every face of `faces` baked ([`bake::face`]), the rectangles
/// packed below the pictures (shelves, tallest first) at a texel side that
/// fits the atlas, and each face's place written into the `number` strip's
/// second and third bands. Returns the atlas grown and the texel side used
/// (Mech heights), or `None` where the atlas has no room at all.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn bake_fields(
    faces: &[bake::Face],
    atlas: &image::RgbaImage,
    rects: &mut image::RgbaImage,
    rows: u32,
) -> Option<(image::RgbaImage, f32)> {
    let top = atlas.height().div_ceil(ATLAS_ALIGN) * ATLAS_ALIGN;
    let room = crate::hardware::remade::MISSION_ATLAS.checked_sub(top)?;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let mut side = bake::TEXEL;
    for _ in 0..6 {
        let texel = side;
        let mut baked: Vec<bake::Baked> = Vec::with_capacity(faces.len());
        std::thread::scope(|scope| {
            let chunks: Vec<_> = faces
                .chunks(faces.len().div_ceil(threads).max(1))
                .map(|chunk| {
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|f| bake::face(f, texel))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            for c in chunks {
                baked.extend(c.join().unwrap_or_default());
            }
        });
        // Shelves, tallest first.
        let mut order: Vec<usize> = (0..baked.len()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(baked[i].size[1]), baked[i].index));
        let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
        let mut places = vec![[0u32; 2]; baked.len()];
        for &i in &order {
            let [w, h] = baked[i].size;
            if x + w > ATLAS_WIDTH {
                x = 0;
                y += shelf;
                shelf = 0;
            }
            places[i] = [x, y];
            x += w;
            shelf = shelf.max(h);
        }
        let used = y + shelf;
        if used > room {
            side *= 1.25;
            continue;
        }
        let mut grown = image::RgbaImage::new(ATLAS_WIDTH, top + used);
        image::imageops::replace(&mut grown, atlas, 0, 0);
        for (b, &[px, py]) in baked.iter().zip(&places) {
            for j in 0..b.size[1] {
                for i in 0..b.size[0] {
                    let c = b.texels[(j * b.size[0] + i) as usize];
                    grown.put_pixel(px + i, top + py + j, image::Rgba([c[0], c[1], c[2], 255]));
                }
            }
            let (x, y) = (b.index as u32 % ROW, b.index as u32 / ROW);
            let two = |v: u32| [(v & 0xFF) as u8, (v >> 8) as u8];
            let ([x0, x1], [y0, y1]) = (two(px), two(top + py));
            let ([w0, w1], [h0, h1]) = (two(b.size[0]), two(b.size[1]));
            rects.put_pixel(x * 2, rows + y, image::Rgba([x0, x1, y0, y1]));
            rects.put_pixel(x * 2 + 1, rows + y, image::Rgba([w0, w1, h0, h1]));
            let ([u0, u1], [v0, v1]) = (two(u32::from(b.origin[0])), two(u32::from(b.origin[1])));
            let [s0, s1] = two(u32::from(b.scale));
            rects.put_pixel(x * 2, rows * 2 + y, image::Rgba([u0, u1, v0, v1]));
            rects.put_pixel(x * 2 + 1, rows * 2 + y, image::Rgba([s0, s1, b.axis, 0]));
        }
        return Some((grown, side));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A face's class from its surface word**, a row a case: the six
    /// channels the remap repaints are paint whatever their colour; a
    /// windscreen is glass whatever its word; the rest is a joint where it is
    /// dark and bare metal otherwise; and the lever takes only its word.
    #[test]
    fn a_faces_class_comes_from_its_word_and_its_colour() {
        let grey = [0.2, 0.2, 0.2];
        let dark = [0.01, 0.01, 0.012];
        let rows: [(u16, bool, [f32; 3], Class); 9] = [
            (0x5000, false, grey, Class::Paint),
            (0x5002, false, dark, Class::Paint),
            (0x500A, false, grey, Class::Paint),
            (0x5001, false, grey, Class::Metal),
            (0x500C, false, grey, Class::Metal),
            (0x7C3F, false, grey, Class::Metal),
            (0x5012, false, dark, Class::Joint),
            (0x5004, true, grey, Class::Glass),
            (0x5012, true, dark, Class::Glass),
        ];
        for (word, glass, colour, class) in rows {
            assert_eq!(class_of(word, glass, colour), class, "{word:#06x} {glass}");
        }
        // The lever's words (ADR 0265's second amendment): unset or blank
        // the default, the blend with the `surface` tune; `archive`, `off`
        // or another word the archive's own paint, as flown before; the
        // trials' two words as he flew them, `blend` with no tune the
        // multiply.
        let words = [
            (None, true, true, None, 2),
            (Some(""), true, true, None, 2),
            (Some("archive"), false, false, None, 0),
            (Some(" Archive "), false, false, Some("surface"), 2),
            (Some("off"), false, false, None, 0),
            (Some("projection"), true, false, None, 0),
            (Some(" Projection "), true, false, None, 0),
            (Some("blend"), true, true, None, 0),
            (Some(" Blend"), true, true, Some("fine"), 1),
            (Some("blend"), true, true, Some(" SURFACE "), 2),
            (Some("blend"), true, true, Some("overlay"), 0),
            (None, true, true, Some("multiply"), 0),
            (None, true, true, Some("overlay"), 2),
        ];
        for (word, chosen, blend, tune_word, tune) in words {
            assert_eq!(chosen_from(word), chosen, "{word:?}");
            assert_eq!(blend_from(word), blend, "{word:?}");
            assert_eq!(tune_from(word, tune_word), tune, "{word:?} {tune_word:?}");
        }
        assert_eq!(TUNES[DEFAULT_TUNE], "surface");
        // The bake: a face lying in `x`, `y` is projected along `z`, its
        // texel (1, 1) holds the fields at its corner, a texel 1/128 of a
        // height; a face of no area takes one value in a 3 x 3 rectangle.
        let square = bake::Face {
            index: 0,
            corners: vec![[0.0; 3], [0.1, 0.0, 0.0], [0.1, 0.1, 0.0], [0.0, 0.1, 0.0]],
        };
        let baked = bake::face(&square, 1.0 / 128.0);
        assert_eq!(
            (baked.origin, baked.scale, baked.size, baked.axis),
            ([32768; 2], 2048, [16, 16], 2)
        );
        let corner = bake::fields([0.0; 3]).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        assert_eq!(baked.texels[17], corner);
        let flat = bake::Face {
            index: 1,
            corners: vec![[0.05; 3]; 4],
        };
        let one = bake::face(&flat, 0.002);
        assert_eq!((one.size, one.scale, one.texels.len()), ([3, 3], 0, 9));
        // Every class has its surface, and the plate values spread over 0..1.
        for class in [Class::Paint, Class::Metal, Class::Joint, Class::Glass] {
            assert!(SURFACE.iter().any(|(k, _)| *k == class));
        }
        let values: Vec<f32> = (0..1000).map(plate).collect();
        let mean = values.iter().sum::<f32>() / 1000.0;
        assert!(values.iter().all(|v| (0.0..1.0).contains(v)) && (mean - 0.5).abs() < 0.05);
        // The lever's shader validates with its fragment stage; unset, the
        // remade text has none of it, so no second pipeline can be made from
        // it (`upload_remade` makes one only for a non-empty `archive`).
        use crate::hardware::remade::{ARCHIVE_BLEND, ARCHIVE_PAINT, SHADER_TEMPLATE};
        let unset = crate::hardware::remade::filled_for_tests();
        assert!(!SHADER_TEMPLATE.contains("fs_archive") && !unset.contains("fs_archive"));
        // The projection's text, and the blend's after it with each tune.
        let mut sources = vec![(unset.clone() + ARCHIVE_PAINT, vec!["fs_archive"])];
        for tune in 0..TUNES.len() {
            sources.push((
                format!("{unset}{ARCHIVE_PAINT}\nconst AB_TUNE: u32 = {tune}u;\n{ARCHIVE_BLEND}"),
                vec!["fs_archive", "vs_archive_blend", "fs_archive_blend"],
            ));
        }
        for (source, entries) in sources {
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("parses: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("validates: {e:?}"));
            for entry in entries {
                assert!(
                    module.entry_points.iter().any(|e| e.name == entry),
                    "{entry}"
                );
            }
        }
    }
}
