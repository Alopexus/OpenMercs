//! **M8's variety on the remade sheets** (task M9, wave 5 stage 5). The
//! owner's Q15 of stage 4 (2026-10-18), asked whether the relief ground's
//! variety should reach the hill faces and sheets: "Yes, but only for the
//! original hill faces and sheets that we have (or will have)
//! remade/enhanced, the originals remain as they were." So the relief
//! ground's material by height, shape and patch, its turned cells against
//! tiling, its slow drift of colour and P8's variant tone per family
//! ([`super::terrain_variety`]) are drawn on **the remade terrain sheets**
//! (sig2's canyon, the lut3/lut4/lut6 valley, every sheet the geometric
//! rollout remakes later), and nowhere else: the archive's own faces and
//! sheets, the remade structures and every structure dressed in a ground
//! image draw as they did. An Enhanced presentation departure with no
//! counterpart in either original build (ADR 0049's M9 section, the
//! divergences list); Classic draws no materials and no remade sheet.
//!
//! **What selects a sheet.** Never the image: a sheet's images are the
//! archive's ground images by pixel key, and the same image dresses
//! structures and archive faces (one material, one bind group). A package
//! says it is a terrain sheet (`remake.json`'s role `terrain-sheet`,
//! [`crate::world_assets::Package::sheet`]); the resident world hands the
//! device the face ranges its sheets' runs (and their visual levels) occupy
//! ([`crate::hardware::world::Upload::sheets`]), and each draw of such a run
//! carries a word in its record (`Draw.gate.w` in `world.wgsl`): 1 where the
//! sheet draws the variety, 2 where it is only marked (an instrument's view
//! with the lever off), 0 on every other draw. A draw is one run of one
//! placement, so a sheet's draw holds sheet faces only.
//!
//! **What the variety reads on a sheet.** The patches, the cells and the
//! macro drift are functions of world `x` and `z` alone, in the frame the
//! relief ground's are (`frame.blend_origin`, `frame.slope_origin`), so a
//! sheet's ground continues the relief ground's pattern across their seam.
//! The height and the shape cannot come from the relief's field: under a
//! sheet the relief's masks hold the ground flat and its field reads no
//! open ground. They come from **the sheet's own surface rasterised into a
//! field of the relief's frame and texel** (512 x 512 over 12.8 km about the
//! start, 25 m a texel): each texel the highest point of the sheets in it,
//! the relief's height where no sheet reaches; then M8's own terms over
//! that surface, the height less its mean over about 200 m and the bulge
//! over its neighbours 25 m away, normalised by their 90th and 95th
//! percentiles over the sheets' open texels (with M8's floors of 4 m and
//! 0.25 m). Its alpha, the sheets' open ground, grows with their lowest
//! point in the texel from 0 on the floor's plane to 1 at [`FADE_HEIGHT`]
//! (10 m): a sheet meets the relief ground only on the floor's plane (ADR
//! 0049 section 5), where the relief's field's alpha is zero too (its masks
//! hold the ground flat round the sheet), so at the seam height and shape
//! are out on both sides and only the world-fixed parts meet. A wall whose
//! texels hold its foot as well as its crest keeps them out too; it takes
//! the steep rock there in any case. It rides behind the relief's field in the
//! same storage binding (texels `SIDE²` on), so no binding is added and the
//! relief ground's texels are the same bytes.
//!
//! `MERCS_SHEET_VARIETY=off` is today's sheets, to the pixel. M8's own
//! levers (`MERCS_TERRAIN_*`) set the parts' strengths on both surfaces;
//! with `MERCS_TERRAIN_VARIETY=off` neither draws it.

use std::ops::Range;

use super::terrain_variety::{self, DOMAIN, SIDE};

/// `MERCS_SHEET_VARIETY=on|off`: M8's variety on the remade sheets; on by
/// default (it draws only where M8 does).
pub const LEVER: &str = "MERCS_SHEET_VARIETY";
/// How high above the floor's plane, world units (10 m), a sheet's lowest
/// point in a texel lifts the height and the shape to their full strength:
/// a sheet meets the relief ground only on the floor's plane (ADR 0049
/// section 5: its border there, the relief's zero), where both are out.
pub const FADE_HEIGHT: f64 = 1_000.0;
/// The draw word of a sheet that draws the variety.
pub const VARIED: u32 = 1;
/// The draw word of a sheet only marked, for an instrument's view.
pub const MARKED: u32 = 2;

/// Whether `word` (the lever's) leaves the variety on: anything but `off`,
/// `0` or `false`.
#[must_use]
pub fn requested_of(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false"
        )
    })
}

/// Whether [`LEVER`] leaves the variety on.
#[must_use]
pub fn requested() -> bool {
    requested_of(std::env::var(LEVER).ok().as_deref())
}

/// **The word a sheet's draws carry this flight**, `None` for no mark:
/// [`VARIED`] where M8 draws and the lever is on and the sheets' field was
/// made; [`MARKED`] where M8's debug view is on and they do not draw it, so
/// the instruments see today's sheets; nothing otherwise.
#[must_use]
pub fn word(field_made: bool) -> Option<u32> {
    word_of(
        terrain_variety::active(),
        requested(),
        field_made,
        terrain_variety::debug() > 0.0,
    )
}

/// [`word`] from its inputs.
#[must_use]
pub fn word_of(m8: bool, requested: bool, field_made: bool, debug: bool) -> Option<u32> {
    if m8 && requested && field_made {
        Some(VARIED)
    } else if debug {
        Some(MARKED)
    } else {
        None
    }
}

/// One remade sheet's triangle in the world: `x`, the height above the
/// floor's plane, `z`, world units.
pub type Triangle = [[f64; 3]; 3];

/// **The sheets' field as made**: `SIDE x SIDE` RGBA texels (red 255 where
/// a sheet covers the texel's centre, green the relative height, blue the
/// curvature, each 128 for none, alpha the sheets' open ground), what
/// normalised it, and what it found.
pub struct Baked {
    pub rgba: Vec<u8>,
    pub covered: usize,
    pub open: usize,
    pub height_scale: f64,
    pub curve_scale: f64,
    /// Of the open texels: past 0.7 a ridge, a trough; past 0.75 high, low.
    pub shares: [f64; 4],
    /// The surface the terms were taken over, world units above the
    /// floor's plane: the sheets' where they cover, the relief's elsewhere.
    pub heights: Vec<f64>,
}

/// The texel `(i, j)`'s centre in world units.
fn centre(corner: [f64; 2], i: usize, j: usize) -> [f64; 2] {
    let step = DOMAIN / SIDE as f64;
    [
        corner[0] + (i as f64 + 0.5) * step,
        corner[1] + (j as f64 + 0.5) * step,
    ]
}

/// **The sheets' highest and lowest surface in each texel**, `[high,
/// low]`, or `None` where no sheet reaches it: every triangle's height
/// interpolated at the texel centres its footprint in `x` and `z` covers,
/// and every corner in the texel it lies in, so a steep wall, whose
/// footprint is a sliver that covers few centres, still marks the texels it
/// stands in with its crest and its foot.
#[must_use]
pub fn surface(
    corner: [f64; 2],
    triangles: impl IntoIterator<Item = Triangle>,
) -> Vec<Option<[f64; 2]>> {
    let n = SIDE;
    let step = DOMAIN / n as f64;
    let mut top: Vec<Option<[f64; 2]>> = vec![None; n * n];
    let mark = |top: &mut Vec<Option<[f64; 2]>>, k: usize, y: f64| {
        top[k] = Some(top[k].map_or([y, y], |[h, l]| [h.max(y), l.min(y)]));
    };
    for [a, b, c] in triangles {
        for v in [a, b, c] {
            let i = ((v[0] - corner[0]) / step).floor();
            let j = ((v[2] - corner[1]) / step).floor();
            if (0.0..n as f64).contains(&i) && (0.0..n as f64).contains(&j) {
                mark(&mut top, j as usize * n + i as usize, v[1]);
            }
        }
        let (ax, az, bx, bz, cx, cz) = (a[0], a[2], b[0], b[2], c[0], c[2]);
        let det = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
        if det.abs() < 1e-6 {
            continue;
        }
        let low_x = ax.min(bx).min(cx);
        let high_x = ax.max(bx).max(cx);
        let low_z = az.min(bz).min(cz);
        let high_z = az.max(bz).max(cz);
        let first = |low: f64, origin: f64| ((low - origin) / step - 0.5).ceil().max(0.0) as usize;
        let last = |high: f64, origin: f64| ((high - origin) / step - 0.5).floor();
        let (i0, j0) = (first(low_x, corner[0]), first(low_z, corner[1]));
        let (i1, j1) = (last(high_x, corner[0]), last(high_z, corner[1]));
        if i1 < 0.0 || j1 < 0.0 {
            continue;
        }
        let (i1, j1) = ((i1 as usize).min(n - 1), (j1 as usize).min(n - 1));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let [x, z] = centre(corner, i, j);
                let l0 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / det;
                let l1 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / det;
                let l2 = 1.0 - l0 - l1;
                if l0 < -1e-9 || l1 < -1e-9 || l2 < -1e-9 {
                    continue;
                }
                let y = l0 * a[1] + l1 * b[1] + l2 * c[1];
                mark(&mut top, j * n + i, y);
            }
        }
    }
    top
}

/// **The sheets' field** about `corner` from the sheets' surface (`top`,
/// [`surface`]: their highest point in a texel is its height) and the
/// relief's height where no sheet reaches (`relief`; the floor's plane,
/// zero, with none). Its alpha grows with the sheets' lowest point in the
/// texel, from 0 on the floor's plane to 1 at [`FADE_HEIGHT`].
#[must_use]
pub fn bake(
    corner: [f64; 2],
    top: &[Option<[f64; 2]>],
    relief: Option<&(dyn Fn(f64, f64) -> f64 + Sync)>,
) -> Baked {
    let n = SIDE;
    let covered: Vec<bool> = top.iter().map(Option::is_some).collect();
    let mut heights = vec![0.0; n * n];
    // The relief where no sheet stands, on all cores, as M8's field.
    let threads = std::thread::available_parallelism().map_or(4, |c| c.get().clamp(1, 16));
    let rows = n.div_ceil(threads);
    std::thread::scope(|scope| {
        for (chunk, h) in heights.chunks_mut(rows * n).enumerate() {
            let top = &top;
            scope.spawn(move || {
                for (k, h) in h.iter_mut().enumerate() {
                    let at = chunk * rows * n + k;
                    *h = match (top[at], relief) {
                        (Some([y, _]), _) => y,
                        (None, Some(relief)) => {
                            let [x, z] = centre(corner, at % n, at / n);
                            relief(x, z)
                        }
                        (None, None) => 0.0,
                    };
                }
            });
        }
    });
    let mean = terrain_variety::box_blur(
        &terrain_variety::box_blur(&heights, terrain_variety::MEAN_TEXELS),
        terrain_variety::MEAN_TEXELS,
    );
    let relative: Vec<f64> = heights.iter().zip(&mean).map(|(h, m)| h - m).collect();
    let d = terrain_variety::CURVE_TEXELS as isize;
    let at = |i: isize, j: isize| {
        heights[(j.clamp(0, n as isize - 1) as usize) * n + i.clamp(0, n as isize - 1) as usize]
    };
    let mut bulge = vec![0.0; n * n];
    for j in 0..n as isize {
        for i in 0..n as isize {
            let around = (at(i + d, j) + at(i - d, j) + at(i, j + d) + at(i, j - d)) / 4.0;
            bulge[j as usize * n + i as usize] = at(i, j) - around;
        }
    }
    let alpha: Vec<f64> = top
        .iter()
        .map(|t| {
            t.map_or(0.0, |[_, low]| {
                let x = (low / FADE_HEIGHT).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            })
        })
        .collect();
    let open: Vec<bool> = alpha.iter().map(|&a| a > 0.5).collect();
    let height_scale =
        terrain_variety::percentile(&relative, &open, terrain_variety::HEIGHT_PERCENTILE)
            .max(terrain_variety::HEIGHT_FLOOR);
    let curve_scale = terrain_variety::percentile(&bulge, &open, terrain_variety::CURVE_PERCENTILE)
        .max(terrain_variety::CURVE_FLOOR);
    let byte = |v: f64| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8;
    let mut rgba = Vec::with_capacity(n * n * 4);
    let mut counts = [0usize; 4];
    for k in 0..n * n {
        if !covered[k] {
            rgba.extend_from_slice(&[0, 128, 128, 0]);
            continue;
        }
        let (h, c) = (relative[k] / height_scale, bulge[k] / curve_scale);
        if open[k] {
            counts[0] += usize::from(c > 0.7);
            counts[1] += usize::from(c < -0.7);
            counts[2] += usize::from(h > 0.75);
            counts[3] += usize::from(h < -0.75);
        }
        rgba.extend_from_slice(&[255, byte(h), byte(c), (alpha[k] * 255.0).round() as u8]);
    }
    let opened = open.iter().filter(|&&o| o).count();
    Baked {
        rgba,
        covered: covered.iter().filter(|&&c| c).count(),
        open: opened,
        height_scale,
        curve_scale,
        shares: counts.map(|c| c as f64 / opened.max(1) as f64),
        heights,
    }
}

/// **The remade sheets' triangles** of `assets`, in the world, heights
/// above the floor's plane at `floor_y` (world `y` up; the sheets lie on or
/// above it, ADR 0049 section 5), and the sheets' runs: each package's name,
/// its placement and its triangles.
fn sheet_triangles(
    assets: &crate::world_assets::Matched,
    floor_y: f64,
) -> (Vec<Triangle>, Vec<(String, usize)>) {
    let mut triangles = Vec::new();
    let mut runs = Vec::new();
    for substitute in assets.substitutes.iter().filter(|s| s.package.sheet) {
        let Some(primitives) = substitute.package.blocks.get(&substitute.block) else {
            continue;
        };
        let before = triangles.len();
        for primitive in primitives {
            let placed: Vec<[f64; 3]> = primitive
                .positions
                .iter()
                .map(|p| {
                    let v = crate::world_assets::place(&substitute.world, substitute.scale, *p);
                    [f64::from(v.x), f64::from(v.y) - floor_y, f64::from(v.z)]
                })
                .collect();
            for t in &primitive.triangles {
                triangles.push(t.map(|i| placed[i as usize]));
            }
        }
        runs.push((
            format!(
                "{}@{}#{}",
                substitute.package.poly, substitute.placement.0, substitute.placement.1
            ),
            triangles.len() - before,
        ));
    }
    (triangles, runs)
}

/// **A flight's remade sheets meet the variety**: with M8 on and the lever
/// on, the sheets of `assets` are rasterised into their field (behind the
/// relief's in M8's binding, [`terrain_variety::set_sheet_field`]); prints
/// what it found. Before the textures are made (`textures::prepare`),
/// which read the field. Returns whether the field was made.
pub fn for_world(assets: &crate::world_assets::Matched, floor_y: f64) -> bool {
    terrain_variety::set_sheet_field(None);
    let sheets = assets
        .substitutes
        .iter()
        .filter(|s| s.package.sheet)
        .count();
    let structures = assets.substitutes.len() - sheets;
    if !terrain_variety::active() {
        if sheets > 0 {
            println!(
                "sheet variety: off with M8 ({}=off): {sheets} remade sheet runs draw as before",
                terrain_variety::LEVER
            );
        }
        return false;
    }
    if !requested() {
        println!(
            "sheet variety: off ({LEVER}=off): {sheets} remade sheet runs draw as before; {structures} remade structure runs never take it"
        );
        return false;
    }
    if sheets == 0 {
        println!(
            "sheet variety: no remade sheet in this flight ({structures} remade structure runs, which never take it)"
        );
        return false;
    }
    let Some((corner, relief)) = terrain_variety::frame() else {
        return false;
    };
    let started = std::time::Instant::now();
    let (triangles, runs) = sheet_triangles(assets, floor_y);
    let below = triangles.iter().flatten().filter(|v| v[1] < -1.0).count();
    let count = triangles.len();
    let top = surface(corner, triangles);
    let made = match &relief {
        Some(relief) => {
            let r = &relief.relief;
            bake(corner, &top, Some(&|x, z| r.height(x, z)))
        }
        None => bake(corner, &top, None),
    };
    println!(
        "sheet variety: on (M9, {LEVER}): {sheets} remade sheet runs, {count} triangles ({}), {structures} remade structure runs and every archive face left as they are; their field made in {:.2} s: {} texels under a sheet, {} open; relative height normalised by {:.1} m, the bulge over 25 m by {:.2} m; of the open texels {:.1}% read past 0.7 as a ridge, {:.1}% as a trough, {:.1}% past 0.75 as high, {:.1}% as low; {below} corners under the floor's plane",
        runs.iter()
            .map(|(name, n)| format!("{name} {n}"))
            .collect::<Vec<_>>()
            .join(", "),
        started.elapsed().as_secs_f64(),
        made.covered,
        made.open,
        made.height_scale / 100.0,
        made.curve_scale / 100.0,
        100.0 * made.shares[0],
        100.0 * made.shares[1],
        100.0 * made.shares[2],
        100.0 * made.shares[3],
    );
    if let Some(path) = std::env::var_os(terrain_variety::FIELD_LEVER).map(std::path::PathBuf::from)
    {
        let path = path.with_extension("sheets.png");
        match image::RgbaImage::from_raw(SIDE as u32, SIDE as u32, made.rgba.clone())
            .map(|i| i.save(&path))
        {
            Some(Ok(())) => println!("sheet variety: field written to {}", path.display()),
            Some(Err(e)) => println!("sheet variety: field not written: {e}"),
            None => println!("sheet variety: field not written: not {SIDE} square"),
        }
        // Its surface, for placing review cameras: 16-bit, 32768 the
        // floor's plane, a decimetre a step.
        let height = path.with_extension("height.png");
        let steps: Vec<u16> = made
            .heights
            .iter()
            .map(|h| (32_768.0 + h / 10.0).round().clamp(0.0, 65_535.0) as u16)
            .collect();
        match image::ImageBuffer::<image::Luma<u16>, _>::from_raw(SIDE as u32, SIDE as u32, steps)
            .map(|i| i.save(&height))
        {
            Some(Ok(())) => println!(
                "sheet variety: surface written to {} (corner {:.0}, {:.0}; {} units a texel)",
                height.display(),
                corner[0],
                corner[1],
                DOMAIN / SIDE as f64
            ),
            Some(Err(e)) => println!("sheet variety: surface not written: {e}"),
            None => println!("sheet variety: surface not written"),
        }
    }
    terrain_variety::set_sheet_field(Some(std::sync::Arc::new(made.rgba)));
    true
}

/// **Which draws take it and which must not** (M9's census, printed once a
/// flight with remade assets): per image a remade sheet wears, its pixel
/// key and how many triangles of remade sheets, of remade structures and of
/// the archive's own faces (left as drawn) wear it, with the archive
/// placements that do, most faces first. The variety is selected by the
/// sheet's draw, so only the first count takes it.
pub fn census(world: &mercs_app::world::MissionWorld, assets: &crate::world_assets::Matched) {
    use std::collections::BTreeMap;
    let keys = super::image_keys(world);
    let mut sheet_faces: BTreeMap<usize, usize> = BTreeMap::new();
    let mut structure_faces: BTreeMap<usize, usize> = BTreeMap::new();
    for substitute in &assets.substitutes {
        let Some(primitives) = substitute.package.blocks.get(&substitute.block) else {
            continue;
        };
        for (primitive, binding) in primitives.iter().zip(&substitute.bindings) {
            let Some(image) = binding.image else {
                continue;
            };
            let counts = if substitute.package.sheet {
                &mut sheet_faces
            } else {
                &mut structure_faces
            };
            *counts.entry(image).or_default() += primitive.triangles.len();
        }
    }
    let sheets = assets
        .substitutes
        .iter()
        .filter(|s| s.package.sheet)
        .count();
    println!(
        "sheet variety census: {sheets} remade sheet runs, {} remade structure runs; {} images on the sheets",
        assets.substitutes.len() - sheets,
        sheet_faces.len()
    );
    let replaced = |index: usize| {
        assets
            .substitutes
            .iter()
            .any(|s| s.original.contains(&index))
    };
    for (&image, &count) in &sheet_faces {
        let mut placements: BTreeMap<String, usize> = BTreeMap::new();
        let mut archive = 0usize;
        for (name, range) in &world.placement_faces {
            let n = range
                .clone()
                .filter(|&i| {
                    i < world.faces.len() && world.faces[i].image == Some(image) && !replaced(i)
                })
                .count();
            if n > 0 {
                archive += n;
                *placements
                    .entry(format!("{}#{}", name.0, name.1))
                    .or_default() += n;
            }
        }
        let mut listed: Vec<(String, usize)> = placements.into_iter().collect();
        listed.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        println!(
            "sheet variety census: image {image} key {}: {count} remade sheet triangles take it; {} remade structure triangles and {archive} archive faces in {} placements do not ({})",
            keys.get(image)
                .copied()
                .flatten()
                .map_or("none".to_owned(), |k| k.hex()),
            structure_faces.get(&image).copied().unwrap_or(0),
            listed.len(),
            listed
                .iter()
                .take(12)
                .map(|(name, n)| format!("{name} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

/// **The face ranges a flight's sheets occupy**, each with the word its
/// draws carry, from the resident world's remade runs (`sheet`, their
/// faces and visual levels); empty with no word.
#[must_use]
pub fn marks(
    runs: impl IntoIterator<Item = (bool, Vec<Range<usize>>)>,
    word: Option<u32>,
) -> Vec<(Range<usize>, u32)> {
    let Some(word) = word else {
        return Vec::new();
    };
    runs.into_iter()
        .filter(|(sheet, _)| *sheet)
        .flat_map(|(_, ranges)| ranges)
        .filter(|r| !r.is_empty())
        .map(|r| (r, word))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_is_on_unless_it_says_off() {
        assert!(requested_of(None));
        assert!(requested_of(Some("on")));
        assert!(requested_of(Some("")));
        assert!(!requested_of(Some(" OFF ")));
        assert!(!requested_of(Some("0")));
        assert!(!requested_of(Some("false")));
    }

    /// The word: varied only with M8 on, the lever on and the field made;
    /// marked for the instruments; nothing else.
    #[test]
    fn a_sheet_draws_the_variety_only_with_m8_the_lever_and_its_field() {
        assert_eq!(word_of(true, true, true, false), Some(VARIED));
        assert_eq!(word_of(true, true, true, true), Some(VARIED));
        assert_eq!(word_of(true, false, true, false), None);
        assert_eq!(word_of(false, true, true, false), None);
        assert_eq!(word_of(true, true, false, false), None);
        assert_eq!(word_of(true, false, false, true), Some(MARKED));
    }

    /// Only the sheets' runs are marked, structures never, with their
    /// visual levels; no word, no mark.
    #[test]
    fn only_sheet_runs_are_marked() {
        let runs = || {
            vec![
                (false, vec![0..10, 40..41]),
                (true, vec![10..20, 30..35, 35..35]),
                (false, vec![20..30, 41..42]),
            ]
        };
        assert_eq!(marks(runs(), Some(VARIED)), vec![(10..20, 1), (30..35, 1)]);
        assert_eq!(marks(runs(), Some(MARKED)), vec![(10..20, 2), (30..35, 2)]);
        assert!(marks(runs(), None).is_empty());
    }

    /// **The sheets' surface and field**: a ridge sheet along `z` (a tent of
    /// two triangle strips, 60 m high, 400 m across) over a flat floor reads
    /// a covered band, high and convex along its crest, its alpha full on
    /// the crest and low at its foot on the floor; a wall seen edge on marks
    /// the texels its corners stand in with its crest and its foot (alpha
    /// zero); the floor beyond is neutral and closed.
    #[test]
    fn a_ridge_sheet_reads_high_convex_and_fades_at_its_foot() {
        let corner = [0.0, 0.0];
        let (x0, x1, xm) = (400_000.0, 440_000.0, 420_000.0);
        let (z0, z1) = (300_000.0, 700_000.0);
        let h = 6_000.0;
        let triangles = vec![
            [[x0, 0.0, z0], [xm, h, z0], [xm, h, z1]],
            [[x0, 0.0, z0], [xm, h, z1], [x0, 0.0, z1]],
            [[xm, h, z0], [x1, 0.0, z0], [x1, 0.0, z1]],
            [[xm, h, z0], [x1, 0.0, z1], [xm, h, z1]],
            [
                [100_000.0, 0.0, 100_000.0],
                [100_000.0, h, 100_000.0],
                [100_000.0, h, 200_000.0],
            ],
        ];
        let top = surface(corner, triangles);
        let step = DOMAIN / SIDE as f64;
        let texel = |x: f64, z: f64| ((z / step) as usize) * SIDE + (x / step) as usize;
        let [crest, _] = top[texel(xm, 500_000.0)].expect("the crest is covered");
        assert!((crest - h).abs() < 400.0, "{crest}");
        assert_eq!(top[texel(100_000.0, 100_000.0)], Some([h, 0.0]));
        assert!(top[texel(100_000.0, 150_000.0)].is_none());
        assert!(top[texel(300_000.0, 500_000.0)].is_none());
        let made = bake(corner, &top, None);
        let px = |x: f64, z: f64| &made.rgba[texel(x, z) * 4..texel(x, z) * 4 + 4];
        let at_crest = px(xm, 500_000.0);
        assert_eq!(at_crest[0], 255);
        assert!(at_crest[1] > 200 && at_crest[2] > 140, "crest {at_crest:?}");
        assert_eq!(at_crest[3], 255, "the crest is open");
        // At the band's foot the alpha is low; on the wall none; beyond,
        // nothing.
        let foot = px(x0 + step * 0.6, 500_000.0);
        assert!(foot[3] < 100, "foot {foot:?}");
        assert_eq!(px(100_000.0, 100_000.0)[3], 0);
        assert_eq!(px(300_000.0, 500_000.0), [0, 128, 128, 0]);
        assert!(made.covered > 0 && made.open > 0 && made.open < made.covered);
    }
}
