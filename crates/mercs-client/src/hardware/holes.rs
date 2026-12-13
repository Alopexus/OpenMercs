//! **The building holes' buffer the world's faces read** (ADR 0125's
//! building holes, `holes.wgsl`): the mission's holes about a pass's eye,
//! found by the fragment through a grid so a fragment with none near reads
//! one word, as the craters' are ([`super::craters`]: the same grid, its
//! cells and its origin).
//!
//! **One storage buffer of words**: [`MOST`] records of [`RECORD_WORDS`]
//! (the centre's `x` and `z` from the grid's origin and its world `y`, the
//! face's unit normal, the radius and the depth, as `f32` bits, then the
//! seed and the scorch's strength), then the grid's headers from
//! [`HEADERS`] (a cell's first list word `<< 8`, its count in the low
//! byte), then the cells' lists (record numbers). A hole is listed in every
//! cell its reach ([`REACH`] radii, the scorch's farthest) touches.

use super::craters::{CELL, GRID, MOST_IN_CELL};
use mercs_render::device::WallHole;

/// The most records the buffer holds: the most holes a mission keeps.
pub const MOST: usize = 256;
/// The words of one record.
pub const RECORD_WORDS: usize = 10;
/// Where the headers start, in words.
pub const HEADERS: usize = MOST * RECORD_WORDS;
/// A hole's reach in its radii: the scorch's rays at their longest.
pub const REACH: f32 = 2.2;
/// The widest radius listed: a reach within one cell across, so a hole is
/// listed in four cells at most.
pub const WIDEST: f32 = (CELL as f32) * 0.5 / REACH;
/// The deepest a hole is drawn into its face (world units, 4 m).
pub const DEEPEST: f32 = 400.0;
/// The buffer's words: the records, the headers and four cells' lists a
/// hole.
pub const WORDS: usize = HEADERS + GRID * GRID + 4 * MOST;

/// **The words for `holes` about the grid's `origin`** (world `x`, `z`,
/// [`super::craters::origin_about`]): those whose reach touches the grid,
/// the first [`MOST`], listed in each cell they touch; empty when none
/// does.
#[must_use]
pub fn pack(holes: &[WallHole], origin: [f64; 2]) -> Vec<u32> {
    let side = GRID as f64 * CELL;
    let mut records: Vec<[u32; RECORD_WORDS]> = Vec::new();
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); GRID * GRID];
    for hole in holes {
        if records.len() >= MOST {
            break;
        }
        let radius = hole.radius.clamp(1.0, WIDEST);
        let reach = f64::from(radius * REACH);
        let (x, z) = (hole.at[0] - origin[0], hole.at[2] - origin[1]);
        if x + reach < 0.0 || z + reach < 0.0 || x - reach >= side || z - reach >= side {
            continue;
        }
        let number = records.len() as u32;
        records.push([
            (x as f32).to_bits(),
            (z as f32).to_bits(),
            (hole.at[1] as f32).to_bits(),
            hole.normal[0].to_bits(),
            hole.normal[1].to_bits(),
            hole.normal[2].to_bits(),
            radius.to_bits(),
            hole.depth.clamp(1.0, DEEPEST).to_bits(),
            hole.seed,
            hole.scorch.clamp(0.0, 1.0).to_bits(),
        ]);
        let span = |c: f64| {
            let low = ((c - reach) / CELL).floor().max(0.0) as usize;
            let high = (((c + reach) / CELL).floor() as usize).min(GRID - 1);
            low..=high
        };
        for j in span(z) {
            for i in span(x) {
                let cell = &mut cells[j * GRID + i];
                if cell.len() < MOST_IN_CELL {
                    cell.push(number);
                }
            }
        }
    }
    if records.is_empty() {
        return Vec::new();
    }
    let mut words = vec![0u32; HEADERS + GRID * GRID];
    for (k, record) in records.iter().enumerate() {
        words[k * RECORD_WORDS..(k + 1) * RECORD_WORDS].copy_from_slice(record);
    }
    for (c, list) in cells.iter().enumerate() {
        if list.is_empty() {
            continue;
        }
        words[HEADERS + c] = ((words.len() as u32) << 8) | list.len() as u32;
        words.extend_from_slice(list);
    }
    debug_assert!(words.len() <= WORDS);
    words
}

/// **The shader's block** (`holes.wgsl`), its constants filled.
#[must_use]
pub fn shader_block() -> String {
    include_str!("holes.wgsl")
        .replace("{{HOLE_HEADERS}}", &format!("{HEADERS}u"))
        .replace("{{HOLE_RECORD}}", &format!("{RECORD_WORDS}u"))
        .replace("{{HOLE_CELL}}", &format!("{:?}", CELL as f32))
        .replace("{{HOLE_GRID}}", &format!("{GRID}"))
        .replace("{{HOLE_REACH}}", &format!("{REACH:?}"))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::craters::origin_about;
    use super::*;

    fn hole(x: f64, z: f64, radius: f32) -> WallHole {
        WallHole {
            at: [x, 1_250.0, z],
            normal: [0.0, 0.0, -1.0],
            radius,
            depth: 80.0,
            seed: 9,
            scorch: 0.6,
        }
    }

    /// **A hole is listed in each cell its reach touches**, and only
    /// there; its record is about the grid's origin, its height world `y`.
    #[test]
    fn a_hole_is_listed_where_it_reaches() {
        let origin = origin_about([10_000.0, -5_000.0]);
        let middle = [origin[0] + 10.5 * CELL, origin[1] + 20.5 * CELL];
        let words = pack(&[hole(middle[0], middle[1], 100.0)], origin);
        assert_eq!(words.len(), HEADERS + GRID * GRID + 1);
        let listed: Vec<usize> = (0..GRID * GRID)
            .filter(|c| words[HEADERS + c] != 0)
            .collect();
        assert_eq!(listed, vec![20 * GRID + 10]);
        let header = words[HEADERS + 20 * GRID + 10];
        assert_eq!(header & 255, 1);
        assert_eq!(words[(header >> 8) as usize], 0);
        assert_eq!(f32::from_bits(words[0]), (10.5 * CELL) as f32);
        assert_eq!(f32::from_bits(words[1]), (20.5 * CELL) as f32);
        assert_eq!(f32::from_bits(words[2]), 1_250.0);
        assert_eq!(f32::from_bits(words[5]), -1.0);
        assert_eq!(f32::from_bits(words[6]), 100.0);
        assert_eq!(f32::from_bits(words[7]), 80.0);
        assert_eq!(words[8], 9);
        assert!((f32::from_bits(words[9]) - 0.6).abs() < 1e-6);
        // On a corner of four cells: in all four.
        let corner = [origin[0] + 5.0 * CELL, origin[1] + 5.0 * CELL];
        let words = pack(&[hole(corner[0], corner[1], 200.0)], origin);
        let listed: Vec<usize> = (0..GRID * GRID)
            .filter(|c| words[HEADERS + c] != 0)
            .collect();
        assert_eq!(
            listed,
            vec![4 * GRID + 4, 4 * GRID + 5, 5 * GRID + 4, 5 * GRID + 5]
        );
    }

    /// **Beyond the grid, nothing**; the widest is held to one cell's
    /// reach, the deepest to [`DEEPEST`]; past [`MOST`], no more records.
    #[test]
    fn the_grid_holds_what_it_can() {
        let origin = [0.0, 0.0];
        let side = GRID as f64 * CELL;
        assert!(pack(&[hole(-2_000.0, 100.0, 200.0)], origin).is_empty());
        assert!(pack(&[hole(side + 2_000.0, 100.0, 200.0)], origin).is_empty());
        let mut wide = hole(side * 0.5, side * 0.5, 5_000.0);
        wide.depth = 9_000.0;
        let words = pack(&[wide], origin);
        assert_eq!(f32::from_bits(words[6]), WIDEST);
        assert_eq!(f32::from_bits(words[7]), DEEPEST);
        let listed = (0..GRID * GRID).filter(|c| words[HEADERS + c] != 0).count();
        assert!(listed <= 4, "{listed}");
        let many: Vec<WallHole> = (0..MOST + 10)
            .map(|k| {
                let (i, j) = ((k % 60) as f64 + 0.5, (k / 60) as f64 + 0.5);
                hole(i * CELL, j * CELL, 100.0)
            })
            .collect();
        let words = pack(&many, origin);
        assert!(words.len() <= WORDS);
        let counted: u32 = (0..GRID * GRID).map(|c| words[HEADERS + c] & 255).sum();
        assert_eq!(counted as usize, MOST);
    }

    /// **The world's Enhanced shader with the holes parses and validates
    /// with no device** (naga), in either light space: a WGSL error would
    /// refuse the world's pipelines and draw no world. The plain variants
    /// read none.
    pub(crate) fn the_holed_world_validates() {
        let validate = |source: &str, what: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        };
        for linear in [false, true] {
            let source = super::super::world::shader_source("enhanced")
                .replace("{{MIPS}}", "true")
                .replace("{{LINEAR_LIGHT}}", if linear { "true" } else { "false" })
                .replace("{{EXPOSURE}}", "0.0")
                .replace("{{SHADING_DEBUG}}", "0u");
            assert!(!source.contains("{{"), "world {linear}");
            assert!(source.contains("@binding(6) var<storage, read> hole_words"));
            assert!(source.contains("holed_face(in, colour.rgb)"));
            validate(&source, if linear { "world, linear" } else { "world" });
        }
        for filter in ["nearest", "linear"] {
            let source = super::super::world::shader_source(filter);
            assert!(!source.contains("hole_words"), "{filter}");
        }
    }
}
