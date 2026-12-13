//! Visual-only sheet levels. The collision loader never reads this sidecar.
//! Each level retains source vertices; a fine vertex maps to an existing coarse
//! endpoint, so interpolation is continuous and chart/border vertices stay fixed.
use super::{Package, Primitive, Substitute, place};
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, MAX_FACE_CORNERS};
use std::collections::BTreeMap;

pub const LEVER: &str = "MERCS_WORLD_SHEET_LOD";
#[derive(Clone, Debug)]
pub struct Level {
    pub triangles: Vec<[u32; 3]>,
    pub targets: Vec<u32>,
    pub normals: Vec<[f32; 3]>,
    /// L12: each triangle's cell ([`model_cells`]); a coarser level's
    /// triangle takes the cell of the finer triangle it was collapsed from.
    pub cells: Vec<u8>,
    /// L12: whether the sidecar pinned the cells' borders (its JSON's
    /// `cells`, checked here), so each cell may take its own level; if not,
    /// every cell of the sheet takes the sheet's level, as W5b drew it.
    pub own_cells: bool,
}
pub type Levels = BTreeMap<usize, Vec<Vec<Level>>>;

/// One primitive's positions and triangles, for [`model_cells`].
pub type Mesh<'a> = (&'a [[f32; 3]], &'a [[u32; 3]]);

/// **The cells of a block's triangles in its own space** (L12): each
/// triangle's middle, in `f64`, sorted into a
/// [`crate::resident_world::sheet_parts::GRID`]-square grid over the
/// middles' extent on the model's `x` and `z`, the last row and column
/// closed; one list per primitive. `tools/remake/world_sheet_lod.py`'s
/// `model_cells` is the same arithmetic, and pins every vertex these cells
/// share, so a cell's border is the same edges at every level.
#[must_use]
pub fn model_cells(primitives: &[Mesh<'_>]) -> Vec<Vec<u8>> {
    const GRID: usize = crate::resident_world::sheet_parts::GRID;
    let middle = |positions: &[[f32; 3]], t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| positions[i as usize].map(f64::from));
        [(a[0] + b[0] + c[0]) / 3.0, (a[2] + b[2] + c[2]) / 3.0]
    };
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for (positions, triangles) in primitives {
        for t in *triangles {
            let m = middle(positions, t);
            for axis in 0..2 {
                low[axis] = low[axis].min(m[axis]);
                high[axis] = high[axis].max(m[axis]);
            }
        }
    }
    primitives
        .iter()
        .map(|(positions, triangles)| {
            triangles
                .iter()
                .map(|t| {
                    let m = middle(positions, t);
                    let index = |axis: usize| {
                        let span = high[axis] - low[axis];
                        if span > 0.0 {
                            (((m[axis] - low[axis]) / span * GRID as f64).floor() as usize)
                                .min(GRID - 1)
                        } else {
                            0
                        }
                    };
                    (index(1) * GRID + index(0)) as u8
                })
                .collect()
        })
        .collect()
}

/// The vertices of `triangles` on a cell's border: in triangles of two or
/// more cells.
fn border_vertices(n: usize, triangles: &[[u32; 3]], cells: &[u8]) -> Vec<bool> {
    let mut first: Vec<Option<u8>> = vec![None; n];
    let mut border = vec![false; n];
    for (t, &cell) in triangles.iter().zip(cells) {
        for &v in t {
            let v = v as usize;
            match first[v] {
                None => first[v] = Some(cell),
                Some(c) if c != cell => border[v] = true,
                Some(_) => {}
            }
        }
    }
    border
}

/// **A cell's border shades as the full level at every level** (L12): a
/// coarser level's normal at a position on a cell's border is the full
/// level's, so two cells at different levels meet with one normal there as
/// well as one position. A border vertex's morph target is itself, so its
/// endpoints agree too.
fn border_normals(primitive: &Primitive, border: &[bool], normals: &mut [[f32; 3]]) {
    let key = |p: [f32; 3]| p.map(|v| if v == 0.0 { 0 } else { v.to_bits() });
    let on: std::collections::HashSet<[u32; 3]> = primitive
        .positions
        .iter()
        .zip(border)
        .filter(|(_, on)| **on)
        .map(|(p, _)| key(*p))
        .collect();
    for (v, p) in primitive.positions.iter().enumerate() {
        if on.contains(&key(*p)) {
            normals[v] = primitive.normals[v];
        }
    }
}

pub fn enabled() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.eq_ignore_ascii_case("off"))
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn word(&mut self) -> Result<u32, String> {
        let bytes = self.0.get(..4).ok_or("truncated sheet LoD")?;
        let v = u32::from_le_bytes(bytes.try_into().unwrap());
        self.0 = &self.0[4..];
        Ok(v)
    }
}

fn fingerprint(bytes: &[u8]) -> String {
    format!(
        "{:016x}",
        bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| (hash
            ^ u64::from(*byte))
        .wrapping_mul(0x100000001b3))
    )
}

pub fn read(package: &Package) -> Result<Levels, String> {
    let meta: serde_json::Value = serde_json::from_slice(
        &std::fs::read(package.dir.join("sheet-lod.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let source = std::fs::read(package.dir.join("model.glb")).map_err(|e| e.to_string())?;
    if meta["source_fingerprint"].as_str() != Some(fingerprint(&source).as_str()) {
        return Err("sheet LoD source geometry/UV/material bytes differ".into());
    }
    let bytes = std::fs::read(package.dir.join("sheet-lod.bin")).map_err(|e| e.to_string())?;
    if meta["sidecar_fingerprint"].as_str() != Some(fingerprint(&bytes).as_str()) {
        return Err("sheet LoD sidecar checksum differs".into());
    }
    if bytes.get(..8) != Some(b"OMLOD001") {
        return Err("wrong sheet LoD format".into());
    }
    let mut r = Reader(&bytes[8..]);
    if r.word()? as usize != package.blocks.len() {
        return Err("sheet LoD block count differs".into());
    }
    // L12: a sidecar built with the cells' borders pinned (version 2).
    let own_cells = meta["cells"]["grid"].as_u64()
        == Some(crate::resident_world::sheet_parts::GRID as u64)
        && meta["cells"]["borders_pinned"].as_bool() == Some(true);
    let mut result = BTreeMap::new();
    for (&block, primitives) in &package.blocks {
        if r.word()? as usize != block || r.word()? as usize != primitives.len() {
            return Err("sheet LoD block/material order differs".into());
        }
        let block_cells = model_cells(
            &primitives
                .iter()
                .map(|p| (p.positions.as_slice(), p.triangles.as_slice()))
                .collect::<Vec<_>>(),
        );
        let mut parts = Vec::new();
        for (primitive, full_cells) in primitives.iter().zip(block_cells) {
            let border =
                border_vertices(primitive.positions.len(), &primitive.triangles, &full_cells);
            let n = r.word()? as usize;
            if n != primitive.positions.len() || r.word()? != 3 {
                return Err("sheet LoD vertex/level count differs".into());
            }
            let mut levels: Vec<Level> = Vec::new();
            for level in 0..3 {
                let count = r.word()? as usize;
                if count == 0 || count > primitive.triangles.len() {
                    return Err("invalid sheet LoD triangle count".into());
                }
                let mut triangles = Vec::with_capacity(count);
                for _ in 0..count {
                    triangles.push([r.word()?, r.word()?, r.word()?]);
                }
                let targets = (0..n).map(|_| r.word()).collect::<Result<Vec<_>, _>>()?;
                if triangles
                    .iter()
                    .flatten()
                    .chain(&targets)
                    .any(|&i| i as usize >= n)
                {
                    return Err("sheet LoD index out of range".into());
                }
                if level == 0 && triangles != primitive.triangles {
                    return Err("sheet LoD does not match full-resolution triangles".into());
                }
                // A coarser triangle's cell is the finer one's it came from.
                let mut cells = Vec::with_capacity(count);
                if let Some(previous) = levels.last() {
                    let mut mapped = Vec::with_capacity(count);
                    for (t, &cell) in previous.triangles.iter().zip(&previous.cells) {
                        let t = t.map(|i| previous.targets[i as usize]);
                        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                            mapped.push(t);
                            cells.push(cell);
                        }
                    }
                    if mapped != triangles {
                        return Err("sheet LoD morph endpoint differs from next level".into());
                    }
                } else {
                    cells.clone_from(&full_cells);
                }
                // L12: a cell's border never moves in a morph, or a cell
                // beside it at another level would open a crack.
                if own_cells
                    && border
                        .iter()
                        .zip(&targets)
                        .enumerate()
                        .any(|(v, (&on, &to))| on && to as usize != v)
                {
                    return Err("sheet LoD declares its cells' borders pinned but one moves".into());
                }
                let normals = if level == 0 {
                    primitive.normals.clone()
                } else {
                    let mut normals =
                        super::sheet_normals::smooth(&primitive.positions, &triangles);
                    if own_cells {
                        border_normals(primitive, &border, &mut normals);
                    }
                    normals
                };
                levels.push(Level {
                    triangles,
                    targets,
                    normals,
                    cells,
                    own_cells,
                });
            }
            parts.push(levels);
        }
        result.insert(block, parts);
    }
    if !r.0.is_empty() {
        return Err("trailing sheet LoD data".into());
    }
    Ok(result)
}

/// Distance in metres from the shared gather eye to the sheet's conservative
/// box; both eyes consume the same recorded draw. No temporal state or sim input.
#[must_use]
pub fn selection(distance: f32) -> (usize, f32) {
    for (level, (start, end)) in [(500., 900.), (1400., 2200.)].into_iter().enumerate() {
        if distance < start {
            return (level, 0.);
        }
        if distance < end {
            let t = ((distance - start) / (end - start)).clamp(0., 1.);
            return (level, t * t * (3. - 2. * t));
        }
    }
    (2, 0.)
}

pub fn count(sub: &Substitute, level: usize) -> usize {
    sub.package
        .lods
        .as_ref()
        .and_then(|l| l.get(&sub.block))
        .map_or(0, |parts| {
            parts.iter().map(|p| p[level].triangles.len()).sum()
        })
}

fn face(sub: &Substitute, primitive: &Primitive, pi: usize, triangle: [u32; 3]) -> Face {
    let binding = sub.bindings[pi];
    let mut f = Face {
        positions: [Vec3::new(0., 0., 0.); MAX_FACE_CORNERS],
        texels: [[0.; 2]; MAX_FACE_CORNERS],
        corners: 3,
        albedo: binding.albedo,
        image: binding.image,
        channel: binding.channel,
        texels_normalised: true,
        ground_light: false,
        depth_offset_steps: 0.,
        damage_level: 0,
        outline: None,
        normal_corners: [0, 1, 2],
        palette_word: None,
    };
    for (k, i) in triangle.into_iter().enumerate() {
        f.positions[k] = place(&sub.world, sub.scale, sub.drawn_at(primitive, i));
        f.texels[k] = primitive.uvs[i as usize];
    }
    f
}

pub fn faces(sub: &Substitute, level: usize) -> Vec<Face> {
    let levels = &sub.package.lods.as_ref().unwrap()[&sub.block];
    let primitives = &sub.package.blocks[&sub.block];
    let mut out = Vec::with_capacity(count(sub, level));
    for (pi, (primitive, levels)) in primitives.iter().zip(levels).enumerate() {
        out.extend(
            levels[level]
                .triangles
                .iter()
                .map(|&t| face(sub, primitive, pi, t)),
        );
    }
    out
}

/// One endpoint face at upload time. Stack-only: do not duplicate the full
/// million-face mesh just to supply vertex targets to the renderer.
pub fn target(sub: &Substitute, level: usize, mut index: usize) -> Option<Face> {
    let levels = sub.package.lods.as_ref()?.get(&sub.block)?;
    let primitives = &sub.package.blocks[&sub.block];
    for (pi, (primitive, levels)) in primitives.iter().zip(levels).enumerate() {
        let l = &levels[level];
        if index < l.triangles.len() {
            return Some(face(
                sub,
                primitive,
                pi,
                l.triangles[index].map(|i| l.targets[i as usize]),
            ));
        }
        index -= l.triangles.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions_are_continuous_and_bounded() {
        assert_eq!(selection(0.), (0, 0.));
        assert_eq!(selection(500.), (0, 0.));
        assert_eq!(selection(700.), (0, 0.5));
        assert_eq!(selection(900.), (1, 0.));
        assert_eq!(selection(1800.), (1, 0.5));
        assert_eq!(selection(2200.), (2, 0.));
        for i in 0..30000 {
            let (l, t) = selection(i as f32 * 0.1);
            assert!(l <= 2 && (0.0..=1.0).contains(&t));
        }
    }

    /// **The cells are the builder's** (`tools/remake/test_sheet_lod.py`'s
    /// `test_cells_match_the_clients_rule`, the same two triangles): the
    /// middles' extent, the last cell closed; and a vertex two cells share
    /// is on a border.
    #[test]
    fn the_cells_are_the_builders() {
        let positions = [
            [0.0, 0.0, 0.0],
            [300.0, 0.0, 0.0],
            [0.0, 0.0, 300.0],
            [800.0, 0.0, 800.0],
            [500.0, 0.0, 800.0],
            [800.0, 0.0, 500.0],
        ];
        let triangles = [[0, 1, 2], [3, 4, 5]];
        let cells = model_cells(&[(&positions[..], &triangles[..])]);
        assert_eq!(cells, vec![vec![0, 63]]);
        let border = border_vertices(4, &[[0, 1, 2], [1, 3, 2]], &[0, 1]);
        assert_eq!(border, vec![false, true, true, false]);
    }
}

#[cfg(test)]
thread_local! {
    static REVIEW: std::cell::Cell<Option<(usize, f32)>> = const { std::cell::Cell::new(None) };
}

pub fn for_draw(distance: f32) -> (usize, f32) {
    #[cfg(test)]
    if let Some(value) = REVIEW.with(std::cell::Cell::get) {
        return value;
    }
    selection(distance)
}

#[cfg(test)]
#[path = "sheet_lod_review.rs"]
mod review;
