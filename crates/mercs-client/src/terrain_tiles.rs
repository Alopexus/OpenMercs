//! **The terrain hook's tiles and their levels of detail** (stream F, task
//! F6 of `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): which tiles a frame draws
//! round the eye, at which level, their heights from the relief's function,
//! and how their edges meet. The device draws them
//! (`crate::hardware::terrain`); the ground relief's drawing (G4) and its
//! debug view before it (`crate::relief_view`) choose them here.
//!
//! **Level 0 is the simulation's tile exactly** (ADR 0048, *7. Tiles*):
//! `mercs_sim::relief::TILE_SIZE` square, a vertex every `TILE_STEP`, at
//! integer world coordinates fixed by the tile's index alone, and each
//! height the function's `f64` rounded to `f32`, as
//! `mercs_sim::relief::ReliefTile` rounds it. **Level `n` is the same square
//! of vertices `2^n` times as far apart**, from the same function: its
//! vertices are level 0's every `2^n`th, so where two levels share a vertex
//! they share its height to the bit, and a coarser edge is stitched by the
//! device to the finer one's ([`Selected::edges`]).

use mercs_render::device::TERRAIN_SIDE;
use mercs_sim::relief::{TILE_SIZE, TILE_STEP, TILE_VERTICES};
use std::collections::HashSet;

// The device's tile is the simulation's.
const _: () = assert!(TERRAIN_SIDE == TILE_VERTICES);

/// The coarsest level a selection reaches: 32 tiles' width a tile, about
/// two kilometres.
pub const COARSEST: u8 = 5;

/// **One tile at one level**: level `level`'s tile `(tx, tz)`, which covers
/// `[tx, tx + 1) × [tz, tz + 1)` times its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    pub level: u8,
    pub tx: i64,
    pub tz: i64,
}

impl TileId {
    /// The side of a tile at this level, in world units.
    #[must_use]
    pub fn size(self) -> i64 {
        TILE_SIZE << self.level
    }

    /// The spacing of its vertices.
    #[must_use]
    pub fn step(self) -> i64 {
        TILE_STEP << self.level
    }

    /// Where vertex `(i, j)` stands, `[x, z]`, computed in `i64` and
    /// converted exactly, as `mercs_terrain::relief::tile_vertex` places a
    /// level-0 vertex.
    #[must_use]
    pub fn vertex(self, i: i64, j: i64) -> (f64, f64) {
        (
            (self.tx * self.size() + i * self.step()) as f64,
            (self.tz * self.size() + j * self.step()) as f64,
        )
    }

    /// Vertex `(0, 0)` less `anchor` ([`anchor`]): whole units, exact in
    /// `f32` within 167 km of it.
    #[must_use]
    pub fn origin_from(self, anchor: [f64; 3]) -> [f32; 3] {
        let (x, z) = self.vertex(0, 0);
        [
            (x - anchor[0]) as f32,
            (-anchor[1]) as f32,
            (z - anchor[2]) as f32,
        ]
    }

    /// The level-`level` tile holding world point `(x, z)`.
    #[must_use]
    pub fn holding(level: u8, x: f64, z: f64) -> Self {
        let size = (TILE_SIZE << level) as f64;
        Self {
            level,
            tx: (x / size).floor() as i64,
            tz: (z / size).floor() as i64,
        }
    }

    /// The horizontal distance from `(x, z)` to the tile's square, zero
    /// inside it.
    #[must_use]
    pub fn distance(self, x: f64, z: f64) -> f64 {
        let (x0, z0) = self.vertex(0, 0);
        let size = self.size() as f64;
        let dx = (x0 - x).max(x - (x0 + size)).max(0.0);
        let dz = (z0 - z).max(z - (z0 + size)).max(0.0);
        (dx * dx + dz * dz).sqrt()
    }

    /// Its four children one level finer.
    #[must_use]
    pub fn children(self) -> [Self; 4] {
        let level = self.level - 1;
        let (x, z) = (self.tx * 2, self.tz * 2);
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| Self {
            level,
            tx: x + i,
            tz: z + j,
        })
    }
}

/// **The point a frame's tiles are placed from**: the eye's whole units
/// along `x` and `z`, on the floor's plane. Every vertex's place from it is
/// then a whole number of units, which `f32` holds exactly, so two tiles'
/// shared vertex is one point to the bit (`mercs_render::device::TerrainTile`).
#[must_use]
pub fn anchor(eye: [f64; 3]) -> [f64; 3] {
    [eye[0].floor(), 0.0, eye[2].floor()]
}

/// The eye less `anchor`, as `mercs_render::device::TerrainFrame::eye`
/// takes it.
#[must_use]
pub fn eye_from(anchor: [f64; 3], eye: [f64; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| (eye[axis] - anchor[axis]) as f32)
}

/// **A tile's heights**, [`TILE_VERTICES`]² of them row by row along `z`,
/// from `height` (world units above the floor plane, as
/// `mercs_terrain::Relief::height` gives them) at each vertex, rounded to
/// `f32`. At level 0 this is `mercs_terrain::Relief::tile` rounded as the
/// simulation rounds it.
#[must_use]
pub fn heights(id: TileId, height: impl Fn(f64, f64) -> f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(TILE_VERTICES * TILE_VERTICES);
    for j in 0..TILE_VERTICES as i64 {
        for i in 0..TILE_VERTICES as i64 {
            let (x, z) = id.vertex(i, j);
            out.push(height(x, z) as f32);
        }
    }
    out
}

/// **A tile's heights and its slopes** (G4): [`heights`]'s, to the bit, and
/// at each vertex the ground's slope `[dh/dx, dh/dz]` by central
/// differences across its neighbours one step away, the edge vertices' from
/// the function one step outside the tile. A vertex two tiles of one level
/// share takes the same slope in both, so a look read from it meets itself
/// across the seam. Each slope carries a level cliff and no riverbed after
/// it (`[dh/dx, dh/dz, 0, 0]`; [`heights_and_slopes_parted`]).
/// The drawn ground takes [`heights_and_slopes_parted`]; the tests compare
/// against this.
#[cfg(test)]
#[must_use]
pub fn heights_and_slopes(
    id: TileId,
    height: impl Fn(f64, f64) -> f64,
) -> (Vec<f32>, Vec<[f32; 4]>) {
    heights_and_slopes_parted(id, |x, z| [height(x, z), 0.0, 0.0])
}

/// **[`heights_and_slopes`] with the cliffs' own slope and the riverbed**
/// (R9, item 11): `parts` gives the height, the cliffs' share of it and the
/// riverbed's share of the ground (0 to 1) at a point
/// (`mercs_terrain::Relief::height_parts`, `RiverField::bed`), and each
/// vertex's record is `[dh/dx, dh/dz, cliffs, bed]`: the ground's slope,
/// the cliffs' alone `[dc/dx, dc/dz]` by the same central differences as
/// two halves in one word ([`pack_halves`]), so the drawn ground can choose
/// a cliff's material by the cliff's own slope and the rest by the
/// ground's (T6), and the bed's share at the vertex, which the riverbed's
/// material is blended by.
#[must_use]
pub fn heights_and_slopes_parted(
    id: TileId,
    parts: impl Fn(f64, f64) -> [f64; 3],
) -> (Vec<f32>, Vec<[f32; 4]>) {
    let side = TILE_VERTICES as i64;
    let wide = TILE_VERTICES + 2;
    let mut ring = Vec::with_capacity(wide * wide);
    for j in -1..=side {
        for i in -1..=side {
            let (x, z) = id.vertex(i, j);
            ring.push(parts(x, z));
        }
    }
    // Vertex `(i, j)` of the tile is `(i + 1, j + 1)` of the ring.
    let at = |i: usize, j: usize, k: usize| ring[j * wide + i][k];
    let across = 2.0 * id.step() as f64;
    let mut heights = Vec::with_capacity(TILE_VERTICES * TILE_VERTICES);
    let mut slopes = Vec::with_capacity(TILE_VERTICES * TILE_VERTICES);
    for j in 1..=TILE_VERTICES {
        for i in 1..=TILE_VERTICES {
            heights.push(at(i, j, 0) as f32);
            slopes.push([
                ((at(i + 1, j, 0) - at(i - 1, j, 0)) / across) as f32,
                ((at(i, j + 1, 0) - at(i, j - 1, 0)) / across) as f32,
                pack_halves(
                    ((at(i + 1, j, 1) - at(i - 1, j, 1)) / across) as f32,
                    ((at(i, j + 1, 1) - at(i, j - 1, 1)) / across) as f32,
                ),
                at(i, j, 2) as f32,
            ]);
        }
    }
    (heights, slopes)
}

/// **Two numbers as half floats in one word**, `a` in the low sixteen bits
/// and `b` in the high, as WGSL's `unpack2x16float` reads them; carried as
/// an `f32`'s bits, which the shader reads as an integer (a word whose high
/// half is zero is a subnormal float, which a device may flush). Rounded to
/// the nearest; past the halves' range, infinite.
#[must_use]
pub fn pack_halves(a: f32, b: f32) -> f32 {
    f32::from_bits(u32::from(half_bits(a)) | (u32::from(half_bits(b)) << 16))
}

/// [`pack_halves`] read back.
#[cfg(test)]
#[must_use]
pub fn unpack_halves(word: f32) -> [f32; 2] {
    let bits = word.to_bits();
    [half_value(bits as u16), half_value((bits >> 16) as u16)]
}

/// An `f32` as IEEE 754's half, rounded to the nearest, ties to even.
fn half_bits(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ffff;
    if exponent == 0xff {
        return sign | 0x7c00 | if mantissa != 0 { 0x200 } else { 0 };
    }
    let e = exponent - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    let (kept, dropped, shift) = if e <= 0 {
        if e < -10 {
            return sign;
        }
        let full = mantissa | 0x80_0000;
        let shift = (14 - e) as u32;
        (full >> shift, full & ((1 << shift) - 1), shift)
    } else {
        ((e as u32) << 10 | (mantissa >> 13), mantissa & 0x1fff, 13)
    };
    let halfway = 1 << (shift - 1);
    let rounded = if dropped > halfway || (dropped == halfway && kept & 1 == 1) {
        kept + 1
    } else {
        kept
    };
    sign | rounded as u16
}

/// A half's value.
#[cfg(test)]
fn half_value(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((h >> 10) & 0x1f);
    let mantissa = f32::from(h & 0x3ff);
    sign * match exponent {
        0 => mantissa * 2f32.powi(-24),
        0x1f => f32::INFINITY,
        e => (1.0 + mantissa / 1024.0) * 2f32.powi(e - 15),
    }
}

/// One tile a frame draws, and how many levels coarser the tile across each
/// of its edges is (`−x`, `+x`, `−z`, `+z`), which the device stitches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selected {
    pub id: TileId,
    pub edges: [u8; 4],
}

/// **The tiles round `(x, z)`, finer near it**: the level-[`COARSEST`]
/// tiles within `reach × 2^COARSEST` of it, each split into its four
/// children while it lies within `reach × 2^(level − 1)`, so level 0 covers
/// everything within `reach` and each level twice the last's distance.
/// They cover their square once, with no gap and no overlap; each knows
/// how much coarser its neighbours are. In tile order.
#[must_use]
pub fn select(x: f64, z: f64, reach: f64) -> Vec<Selected> {
    let outer = reach * f64::from(1u32 << COARSEST);
    let low = TileId::holding(COARSEST, x - outer, z - outer);
    let high = TileId::holding(COARSEST, x + outer, z + outer);
    let mut chosen: Vec<TileId> = Vec::new();
    let mut open: Vec<TileId> = Vec::new();
    for tz in low.tz..=high.tz {
        for tx in low.tx..=high.tx {
            let id = TileId {
                level: COARSEST,
                tx,
                tz,
            };
            if id.distance(x, z) < outer {
                open.push(id);
            }
        }
    }
    while let Some(id) = open.pop() {
        if id.level > 0 && id.distance(x, z) < reach * f64::from(1u32 << (id.level - 1)) {
            open.extend(id.children());
        } else {
            chosen.push(id);
        }
    }
    chosen.sort_unstable();
    let held: HashSet<TileId> = chosen.iter().copied().collect();
    chosen
        .iter()
        .map(|&id| {
            let size = id.size() as f64;
            let (x0, z0) = id.vertex(0, 0);
            let half = size / 2.0;
            // Just across each edge's middle.
            let across = [
                (x0 - 1.0, z0 + half),
                (x0 + size + 1.0, z0 + half),
                (x0 + half, z0 - 1.0),
                (x0 + half, z0 + size + 1.0),
            ];
            let edges = across.map(|(ax, az)| {
                (id.level + 1..=COARSEST)
                    .find(|&level| held.contains(&TileId::holding(level, ax, az)))
                    .map_or(0, |level| level - id.level)
            });
            Selected { id, edges }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::device::{Device, ResidentWorldFrame, TerrainFrame, TerrainTile};
    use mercs_render::math::{Mat4, Vec3};
    use mercs_render::raster::Lighting;
    use mercs_render::texture::SkyAnimation;

    /// **Level 0 is the simulation's tile** and a coarser level's vertices
    /// are level 0's every `2^n`th, to the bit.
    #[test]
    fn a_coarser_tile_shares_its_vertices_with_the_finest() {
        let height = |x: f64, z: f64| (x * 0.001).sin() * 300.0 + z * 0.0123;
        let fine = TileId {
            level: 0,
            tx: -37,
            tz: 12,
        };
        assert_eq!(fine.size(), TILE_SIZE);
        assert_eq!(fine.vertex(16, 16), (-36.0 * 6_400.0, 13.0 * 6_400.0));
        let coarse = TileId {
            level: 2,
            tx: -10,
            tz: 3,
        };
        // Coarse (−10, 3) at level 2 covers fine tiles −40..−36 by 12..16,
        // a coarse vertex every 1,600 units: fine (−37, 12)'s first vertex
        // is the coarse one at (12, 0), its last at (16, 4).
        let coarse_heights = heights(coarse, height);
        let fine_heights = heights(fine, height);
        assert_eq!(coarse.vertex(12, 0), fine.vertex(0, 0));
        assert_eq!(coarse_heights[12].to_bits(), fine_heights[0].to_bits());
        assert_eq!(coarse.vertex(16, 4), fine.vertex(16, 16));
        assert_eq!(
            coarse_heights[4 * 17 + 16].to_bits(),
            fine_heights[16 * 17 + 16].to_bits()
        );
        // Every fourth fine vertex along a row is a coarse one.
        for i in 0..=4 {
            assert_eq!(coarse.vertex(12 + i, 2), fine.vertex(4 * i, 8));
            assert_eq!(
                coarse_heights[2 * 17 + 12 + i as usize].to_bits(),
                fine_heights[8 * 17 + 4 * i as usize].to_bits()
            );
        }
    }

    /// **The slopes come with the same heights**, to the bit; a plane's
    /// slope is its gradient; and two tiles of a level give the vertices
    /// they share one slope.
    #[test]
    fn slopes_are_the_functions_and_agree_across_a_seam() {
        let height = |x: f64, z: f64| (x * 0.001).sin() * 300.0 + (z * 0.0007).cos() * 450.0;
        for level in [0u8, 2] {
            let left = TileId {
                level,
                tx: -3,
                tz: 5,
            };
            let right = TileId { tx: -2, ..left };
            let (h, s) = heights_and_slopes(left, height);
            assert_eq!(
                h.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                heights(left, height)
                    .iter()
                    .map(|v| v.to_bits())
                    .collect::<Vec<_>>()
            );
            let (_, t) = heights_and_slopes(right, height);
            let last = TILE_VERTICES - 1;
            for j in 0..TILE_VERTICES {
                assert_eq!(
                    s[j * TILE_VERTICES + last],
                    t[j * TILE_VERTICES],
                    "{level} {j}"
                );
            }
        }
        let plane = |x: f64, z: f64| 0.25 * x - 0.125 * z + 40.0;
        let (_, s) = heights_and_slopes(
            TileId {
                level: 1,
                tx: 7,
                tz: -9,
            },
            plane,
        );
        for slope in s {
            assert_eq!(slope, [0.25, -0.125, 0.0, 0.0]);
        }
    }

    /// **A cliff's slope comes apart from the ground's** (R9): the heights
    /// are the whole's, to the bit, the first two slopes the whole's and
    /// the last two the cliff part's alone.
    #[test]
    fn a_cliff_s_slope_comes_apart_from_the_ground_s() {
        let ground = |x: f64, z: f64| 0.25 * x - 0.125 * z + 40.0;
        let cliff = |x: f64, _z: f64| 0.5 * x;
        let id = TileId {
            level: 0,
            tx: 3,
            tz: 4,
        };
        let (h, s) =
            heights_and_slopes_parted(id, |x, z| [ground(x, z) + cliff(x, z), cliff(x, z), 0.25]);
        let (whole, _) = heights_and_slopes(id, |x, z| ground(x, z) + cliff(x, z));
        assert_eq!(h, whole);
        for slope in s {
            assert_eq!(slope[..2], [0.75, -0.125]);
            assert_eq!(unpack_halves(slope[2]), [0.5, 0.0]);
            assert_eq!(slope[3], 0.25);
        }
    }

    /// **Two halves in a word** read back as they went in, where a half
    /// holds them, and round to the nearest where it does not.
    #[test]
    fn halves_pack_and_read_back() {
        for (a, b) in [(0.0, 0.0), (0.5, -3.5), (1.0, 0.0), (-0.0001, 65504.0)] {
            let [x, y] = unpack_halves(pack_halves(a, b));
            assert!((x - a).abs() <= a.abs() / 1024.0 + 1e-7, "{a} read {x}");
            assert!((y - b).abs() <= b.abs() / 1024.0, "{b} read {y}");
        }
        assert_eq!(unpack_halves(pack_halves(1.0 + 1.0 / 4096.0, 0.0))[0], 1.0);
        assert_eq!(unpack_halves(pack_halves(70_000.0, 0.0))[0], f32::INFINITY);
        // Level cliffs are the zero word, as the unparted slopes carry.
        assert_eq!(pack_halves(0.0, 0.0).to_bits(), 0);
    }

    /// **The selection covers its square once**, finer near the eye, and
    /// each tile's edges name how much coarser the tile across is.
    #[test]
    fn the_selection_tiles_the_ground_once_and_knows_its_neighbours() {
        let (x, z) = (183_456.5, -91_234.25);
        let reach = 51_200.0;
        let tiles = select(x, z, reach);
        // Level 0 under the eye, coarser further out.
        let under = tiles
            .iter()
            .find(|t| t.id.distance(x, z) == 0.0)
            .expect("a tile under the eye");
        assert_eq!(under.id.level, 0);
        for t in &tiles {
            if t.id.level > 0 {
                assert!(t.id.distance(x, z) >= reach * f64::from(1u32 << (t.id.level - 1)));
            }
        }
        // No two overlap, and every level-0 cell within the reach is covered
        // exactly once.
        let covering = |px: f64, pz: f64| {
            tiles
                .iter()
                .filter(|t| {
                    let (x0, z0) = t.id.vertex(0, 0);
                    let s = t.id.size() as f64;
                    px >= x0 && px < x0 + s && pz >= z0 && pz < z0 + s
                })
                .count()
        };
        for k in 0..2_000 {
            let a = f64::from(k) * 0.618_034 * std::f64::consts::TAU;
            let r = f64::from(k % 97) / 97.0 * reach * 12.0;
            assert_eq!(covering(x + r * a.cos(), z + r * a.sin()), 1, "{k}");
        }
        // Edges: a tile's neighbour across a stitched edge is that much
        // coarser; across any other it is as fine or finer.
        let mut stitched = 0;
        for t in &tiles {
            let size = t.id.size() as f64;
            let (x0, z0) = t.id.vertex(0, 0);
            let across = [
                (x0 - 1.0, z0 + size / 2.0),
                (x0 + size + 1.0, z0 + size / 2.0),
                (x0 + size / 2.0, z0 - 1.0),
                (x0 + size / 2.0, z0 + size + 1.0),
            ];
            for (side, (ax, az)) in across.into_iter().enumerate() {
                let Some(other) = tiles.iter().find(|o| {
                    let (ox, oz) = o.id.vertex(0, 0);
                    let s = o.id.size() as f64;
                    ax >= ox && ax < ox + s && az >= oz && az < oz + s
                }) else {
                    continue;
                };
                let expected = other.id.level.saturating_sub(t.id.level);
                assert_eq!(t.edges[side], expected, "{t:?} side {side}");
                stitched += usize::from(expected > 0);
            }
        }
        assert!(stitched > 0, "no level meets a coarser one");
    }

    /// **A GPU test that outlives its deadline ends the process**, as the
    /// world's do (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// A rough made-up relief: hills a few metres high and about twenty
    /// metres across, held flat where it would dip below a level.
    fn rough(x: f64, z: f64) -> f64 {
        let h = (x * 0.003).sin() * (z * 0.0021).cos() * 900.0
            + (x * 0.0007 + z * 0.0005).sin() * 600.0;
        if h < -500.0 { 0.0 } else { h + 500.0 }
    }

    struct Rough;

    impl mercs_sim::relief::ReliefSource for Rough {
        fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
            let id = TileId { level: 0, tx, tz };
            let mut out = Vec::new();
            for j in 0..TERRAIN_SIDE as i64 {
                for i in 0..TERRAIN_SIDE as i64 {
                    let (x, z) = id.vertex(i, j);
                    out.push(rough(x, z));
                }
            }
            out
        }

        fn bound(&self) -> f64 {
            2_000.0
        }
    }

    /// The pass's terms for a camera at `eye` looking along `forward`, lit
    /// and unfogged.
    fn frame_at<'a>(eye: Vec3, forward: Vec3, aspect: f32) -> ResidentWorldFrame<'a> {
        ResidentWorldFrame {
            view_projection: Mat4::perspective(1.0, aspect, 100.0, 4_000_000.0).multiply(
                Mat4::look_along(
                    Vec3::new(0.0, 0.0, 0.0),
                    forward.normalised(),
                    Vec3::new(0.0, 1.0, 0.0),
                ),
            ),
            eye,
            lighting: Lighting::default(),
            fog: None,
            far: f32::INFINITY,
            backface: false,
            sky: SkyAnimation::STILL,
            floor_texels: None,
        }
    }

    /// **The device draws a tile where the simulation's triangles are**:
    /// one level-0 tile of a rough relief with flat cells, drawn through the
    /// terrain hook with its flat cells left out, against the simulation's
    /// own triangles for it (`mercs_sim::relief::ReliefTile::triangles`)
    /// drawn as flat faces through the stage. The pixels each covers agree
    /// but for the triangles' edges; the flat cells are not drawn by either.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_tile_covers_the_simulations_triangles() {
        let _watchdog = watchdog("a_tile_covers_the_simulations_triangles");
        use mercs_render::raster::{DrawStats, Face, Reach};
        use mercs_render::submit::Stage;
        let (width, height) = (480u32, 320u32);
        let (tx, tz) = (3i64, -2i64);
        let field = mercs_sim::relief::ReliefField::new(std::sync::Arc::new(Rough));
        let tile = field.tile(tx, tz);
        let id = TileId { level: 0, tx, tz };
        let heights = heights(id, rough);
        let triangles = tile.triangles(tx, tz);
        let (_, raised) = crate::hardware::terrain::cell_indices(&heights, 0, [0; 4]);
        assert_eq!(raised / 3, triangles.len());
        assert!(
            tile.cells() < crate::hardware::terrain::CELLS * crate::hardware::terrain::CELLS,
            "the tile holds flat cells"
        );
        // Above the tile's middle, looking down and across it.
        let (x0, z0) = id.vertex(0, 0);
        let eye = Vec3::new((x0 + 3_200.0) as f32, 3_500.0, (z0 + 9_000.0) as f32);
        let forward = Vec3::new(0.0, -0.55, -1.0).normalised();
        let background = [255, 0, 0, 255];
        let mut device = crate::hardware::Hardware::headless(width, height).expect("an adapter");
        let aspect = width as f32 / height as f32;
        // The stage's: the simulation's triangles as flat white faces, both
        // sides drawn.
        let faces: Vec<Face> = triangles
            .iter()
            .map(|t| Face::triangle(t.map(|v| Vec3::new(v.x, v.y, v.z)), [255, 255, 255]))
            .collect();
        assert_eq!(device.begin_frame(background), Ok(true));
        let projection = Mat4::perspective(1.0, aspect, 100.0, 4_000_000.0);
        Stage::new(&mut device, (width, height)).faces(
            &mut DrawStats::default(),
            projection.multiply(Mat4::look_along(eye, forward, Vec3::new(0.0, 1.0, 0.0))),
            &faces,
            Lighting::default(),
            &[],
            SkyAnimation::STILL,
            Reach {
                far: f32::INFINITY,
                fog: None,
                eye: None,
            },
        );
        device.frame_boundary();
        let stage = device.read_back().expect("a read-back").colour;
        // The hook's, its flat cells left out.
        assert_eq!(device.begin_frame(background), Ok(true));
        let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = anchor(eye64);
        assert!(device.draw_terrain(
            &TerrainFrame {
                craters: None,
                frame: frame_at(eye, forward, aspect),
                eye: eye_from(anchor, eye64),
                depth_offset_steps: 0.0,
                contour: 0.0,
                ground: None,
            },
            &[TerrainTile {
                key: 1,
                heights: &heights,
                spacing: id.step() as f32,
                origin: id.origin_from(anchor),
                edges: [0; 4],
                raised: [200, 200, 200],
                flat: None,
                slopes: &[],
            }],
        ));
        device.frame_boundary();
        let hook = device.read_back().expect("a read-back").colour;
        let drawn = |c: &[u8; 4]| c[..3] != background[..3];
        let covered = stage.iter().filter(|c| drawn(c)).count();
        let differ = stage
            .iter()
            .zip(&hook)
            .filter(|(a, b)| drawn(a) != drawn(b))
            .count();
        println!(
            "one tile, {} of its {} cells raised: the stage's triangles cover {covered} pixels, the hook's differ from them at {differ}",
            tile.cells(),
            crate::hardware::terrain::CELLS * crate::hardware::terrain::CELLS
        );
        assert!(covered > 5_000, "{covered}");
        assert!(differ * 100 < covered, "{differ} of {covered}");
    }

    /// **Levels of detail meet with no crack**: the tiles round a point of
    /// a rough relief, five levels of them, seen at a slant from 200 m up so
    /// every pixel is ground, drawn stitched and then with every edge
    /// unstitched. Stitched, no pixel shows the background through the
    /// ground; unstitched (the control), the cracks at the levels' seams
    /// do.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn levels_of_detail_meet_with_no_crack() {
        let _watchdog = watchdog("levels_of_detail_meet_with_no_crack");
        let (width, height) = (480u32, 320u32);
        let centre = (183_456.0f64, -91_234.0f64);
        let selected = select(centre.0, centre.1, 3_200.0);
        let levels: std::collections::BTreeSet<u8> = selected.iter().map(|s| s.id.level).collect();
        assert!(levels.len() >= 5, "{levels:?}");
        let stitched_edges = selected
            .iter()
            .filter(|s| s.edges.iter().any(|e| *e > 0))
            .count();
        let heights: Vec<Vec<f32>> = selected.iter().map(|s| heights(s.id, rough)).collect();
        let eye = Vec3::new(centre.0 as f32, 20_000.0, (centre.1 + 12_000.0) as f32);
        let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = anchor(eye64);
        let forward = Vec3::new(0.0, -1.0, -0.8).normalised();
        let aspect = width as f32 / height as f32;
        let background = [255, 0, 0, 255];
        let mut device = crate::hardware::Hardware::headless(width, height).expect("an adapter");
        let mut draw = |stitch: bool| {
            let tiles: Vec<TerrainTile<'_>> = selected
                .iter()
                .zip(&heights)
                .map(|(s, h)| TerrainTile {
                    key: (u64::from(s.id.level) << 56)
                        ^ ((s.id.tx as u64 & 0xFF_FFFF) << 28)
                        ^ (s.id.tz as u64 & 0xFFF_FFFF),
                    heights: h,
                    spacing: s.id.step() as f32,
                    origin: s.id.origin_from(anchor),
                    edges: if stitch { s.edges } else { [0; 4] },
                    raised: [40, 200, 60],
                    flat: Some([90, 90, 90]),
                    slopes: &[],
                })
                .collect();
            assert_eq!(device.begin_frame(background), Ok(true));
            assert!(device.draw_terrain(
                &TerrainFrame {
                    craters: None,
                    frame: frame_at(eye, forward, aspect),
                    eye: eye_from(anchor, eye64),
                    depth_offset_steps: 1.0,
                    contour: 0.0,
                    ground: None,
                },
                &tiles,
            ));
            device.frame_boundary();
            device
                .read_back()
                .expect("a read-back")
                .colour
                .iter()
                .filter(|c| c[..3] == background[..3])
                .count()
        };
        let stitched = draw(true);
        let unstitched = draw(false);
        println!(
            "{} tiles over levels {levels:?}, {stitched_edges} with a stitched edge: the background shows through at {stitched} pixels stitched, {unstitched} unstitched",
            selected.len()
        );
        assert_eq!(stitched, 0);
        assert!(unstitched > 0, "the control shows no crack");
    }

    /// **A held tile stitched again draws as one taken up fresh**
    /// (2026-10-12): the device holds a tile drawn with its edges level, and
    /// drawn next with two edges stitched it rewrites only that slot's cells;
    /// the frame matches, to the byte, a fresh device's taking the stitched
    /// tile up whole. The control: the level edges draw differently.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_restitched_tile_draws_as_a_fresh_one() {
        let _watchdog = watchdog("a_restitched_tile_draws_as_a_fresh_one");
        let (width, height) = (480u32, 320u32);
        let id = TileId {
            level: 1,
            tx: 3,
            tz: -2,
        };
        let heights = heights(id, rough);
        let (x0, z0) = id.vertex(0, 0);
        let size = id.size() as f64;
        let eye = Vec3::new((x0 + size / 2.0) as f32, 9_000.0, (z0 + size * 1.4) as f32);
        let forward = Vec3::new(0.0, -0.6, -1.0).normalised();
        let aspect = width as f32 / height as f32;
        let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = anchor(eye64);
        let background = [0, 0, 0, 255];
        let draw = |device: &mut crate::hardware::Hardware, edges: [u8; 4]| {
            assert_eq!(device.begin_frame(background), Ok(true));
            assert!(device.draw_terrain(
                &TerrainFrame {
                    craters: None,
                    frame: frame_at(eye, forward, aspect),
                    eye: eye_from(anchor, eye64),
                    depth_offset_steps: 0.0,
                    contour: 1.0,
                    ground: None,
                },
                &[TerrainTile {
                    key: 7,
                    heights: &heights,
                    spacing: id.step() as f32,
                    origin: id.origin_from(anchor),
                    edges,
                    raised: [200, 180, 160],
                    flat: Some([90, 90, 90]),
                    slopes: &[],
                }],
            ));
            device.frame_boundary();
            device.read_back().expect("a read-back").colour
        };
        let stitched = [1, 0, 1, 0];
        let mut held = crate::hardware::Hardware::headless(width, height).expect("an adapter");
        let level = draw(&mut held, [0; 4]);
        let again = draw(&mut held, stitched);
        assert_eq!(
            held.terrain_census(),
            Some((1, 1, 1)),
            "taken up once, stitched again once"
        );
        let mut fresh = crate::hardware::Hardware::headless(width, height).expect("an adapter");
        let whole = draw(&mut fresh, stitched);
        assert_eq!(fresh.terrain_census(), Some((1, 0, 1)));
        assert!(again == whole, "the restitched tile draws as the fresh one");
        let differ = level.iter().zip(&whole).filter(|(a, b)| a != b).count();
        assert!(differ > 0, "the control: the stitched edges show");
    }
}
