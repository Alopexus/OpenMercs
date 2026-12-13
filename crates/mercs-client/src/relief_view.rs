//! **The ground relief's debug view**: `MERCS_RELIEF_VIEW=1` draws the
//! simulation's relief in a flight flown with ground detail on
//! (`MERCS_RELIEF=<strength>`, ADR 0048), so the owner can see the ground he
//! is walking on until G4 draws it properly. **A tool, not a look**: off by
//! default, read from the environment only, and nothing of it reaches the
//! simulation, a replay or a saved setting.
//!
//! **What it draws, in place of the floor**: the relief's tiles round the
//! eye through the terrain hook (`crate::hardware::terrain`, task F6), in
//! one plain colour, each triangle lit flat by its own plane; a cell whose
//! four corners are all exactly zero, where the simulation leaves the
//! original's flat floor, in grey at the floor's height. **Within
//! [`REACH`] of the eye the tiles are the simulation's own** (level 0 of
//! `crate::terrain_tiles`: every vertex's height the function's, rounded
//! to `f32` as `mercs_sim::relief::ReliefTile` rounds it, each cell split
//! as the simulation splits it); beyond, coarser levels of the same
//! function, out past the floor's edge. The floor itself is not drawn while
//! the view is, so a dip below the floor's plane is seen as well as a rise.
//!
//! The heights come from the one `mercs_terrain::Relief` the simulation's
//! support and scenery read ([`mercs_app::relief_install::install_sharing`]),
//! never from the simulation's own tile cache, so drawing them builds no
//! tile there.

use crate::terrain_tiles::{self, TileId};
use mercs_app::relief_install::TerrainRelief;
use mercs_render::device::{Device, ResidentWorldFrame, TerrainFrame, TerrainTile};
use mercs_render::math::Vec3;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// `MERCS_RELIEF_VIEW=1` (or `on`): the view, in a flight with ground
/// detail on.
pub const LEVER: &str = "MERCS_RELIEF_VIEW";

/// How far round the eye the simulation's own tiles are drawn: 512 m.
pub const REACH: f64 = 51_200.0;

/// A contour line every metre of height across a raised cell.
pub const CONTOUR: f32 = 100.0;

/// The colour of a raised cell, and of a flat one.
pub const RAISED: [u8; 3] = [214, 112, 40];
pub const FLAT: [u8; 3] = [118, 118, 118];

/// Tiles of heights kept beyond the frame's own before the cache is cut
/// back to them.
const KEPT: usize = 8_192;

/// Whether the lever asks for the view.
#[must_use]
pub fn requested() -> bool {
    lever_on(std::env::var(LEVER).ok().as_deref())
}

fn lever_on(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        let v = v.trim();
        v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true")
    })
}

/// Counts the views made, so a device never takes one mission's tile for
/// another's.
static VIEWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// **The view of one mission's relief**: the function, and the heights of
/// every tile drawn so far.
pub struct ReliefView {
    relief: Arc<TerrainRelief>,
    view: u64,
    tiles: RefCell<HashMap<TileId, Vec<f32>>>,
    /// Whether a device that draws no terrain was reported, and whether
    /// the first frame drawn was.
    refused: std::cell::Cell<bool>,
    reported: std::cell::Cell<bool>,
}

impl std::fmt::Debug for ReliefView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReliefView")
            .field("view", &self.view)
            .field("tiles", &self.tiles.borrow().len())
            .finish_non_exhaustive()
    }
}

/// A tile's key for the device: the view and the tile, mixed.
fn key(view: u64, id: TileId) -> u64 {
    let mix = |z: u64| {
        let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let mut h = mix(view.wrapping_add(0x9e37_79b9_7f4a_7c15));
    h = mix(h ^ u64::from(id.level));
    h = mix(h ^ id.tx as u64);
    mix(h ^ (id.tz as u64).rotate_left(32))
}

impl ReliefView {
    /// The view of `relief`, the relief the simulation was given.
    #[must_use]
    pub fn new(relief: Arc<TerrainRelief>) -> Self {
        Self {
            relief,
            view: VIEWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            tiles: RefCell::new(HashMap::new()),
            refused: std::cell::Cell::new(false),
            reported: std::cell::Cell::new(false),
        }
    }

    /// The view when the lever asks for it and the flight has a relief.
    /// Says which on the log.
    #[must_use]
    pub fn when_requested(relief: Option<Arc<TerrainRelief>>) -> Option<Self> {
        if !requested() {
            return None;
        }
        let Some(relief) = relief else {
            println!(
                "relief view: {LEVER} is set, but this flight has no ground relief (MERCS_RELIEF=<strength> puts it under the mission)"
            );
            return None;
        };
        println!(
            "relief view: the simulation's relief tiles drawn in place of the floor ({LEVER}); within {:.0} m of the eye each tile is the simulation's own, coarser levels of the same function beyond; amplitude {:.0}",
            REACH / 100.0,
            relief.relief.amplitude(),
        );
        Some(Self::new(relief))
    }

    /// A tile's heights, from the relief's own function.
    fn heights(&self, id: TileId) -> Vec<f32> {
        terrain_tiles::heights(id, |x, z| self.relief.relief.height(x, z))
    }

    /// **Draw the relief round `eye`** with `frame`'s camera, light and
    /// fog, at the floor's depth offset. `false` when the device draws no
    /// terrain, which is then said once; the caller draws the floor.
    pub fn draw(
        &self,
        device: &mut dyn Device,
        frame: ResidentWorldFrame<'_>,
        eye: Vec3,
        depth_offset_steps: f32,
    ) -> bool {
        if !device.draws_terrain() {
            if !self.refused.replace(true) {
                println!("relief view: this renderer draws no terrain; the floor is drawn");
            }
            return false;
        }
        let at = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = terrain_tiles::anchor(at);
        let selected = terrain_tiles::select(at[0], at[2], REACH);
        let mut tiles = self.tiles.borrow_mut();
        if tiles.len() > KEPT {
            let wanted: std::collections::HashSet<TileId> = selected.iter().map(|s| s.id).collect();
            tiles.retain(|id, _| wanted.contains(id));
        }
        for s in &selected {
            tiles.entry(s.id).or_insert_with(|| self.heights(s.id));
        }
        let drawn: Vec<TerrainTile<'_>> = selected
            .iter()
            .map(|s| TerrainTile {
                key: key(self.view, s.id),
                heights: &tiles[&s.id],
                spacing: s.id.step() as f32,
                origin: s.id.origin_from(anchor),
                edges: s.edges,
                raised: RAISED,
                flat: Some(FLAT),
                slopes: &[],
            })
            .collect();
        let drew = device.draw_terrain(
            &TerrainFrame {
                craters: None,
                frame,
                eye: terrain_tiles::eye_from(anchor, at),
                depth_offset_steps,
                contour: CONTOUR,
                ground: None,
            },
            &drawn,
        );
        // **The first frame's census**, for the log: the tiles by level, and
        // the simulation's own tiles' raised cells and heights.
        if drew && !self.reported.replace(true) {
            let mut levels = [0usize; terrain_tiles::COARSEST as usize + 1];
            let (mut raised, mut low, mut high) = (0usize, f32::MAX, f32::MIN);
            for (s, tile) in selected.iter().zip(&drawn) {
                levels[usize::from(s.id.level)] += 1;
                if s.id.level == 0 {
                    let (_, count) =
                        crate::hardware::terrain::cell_indices(tile.heights, 0, [0; 4]);
                    raised += count / 6;
                    for h in tile.heights {
                        low = low.min(*h);
                        high = high.max(*h);
                    }
                }
            }
            println!(
                "relief view: {} tiles drawn round ({:.0}, {:.0}), by level {levels:?}; the {} simulation tiles within {:.0} m hold {raised} raised cells, heights {:.0} to {:.0} units",
                drawn.len(),
                eye.x,
                eye.z,
                levels[0],
                REACH / 100.0,
                low,
                high,
            );
        }
        drew
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::relief::{ReliefField, ReliefSource, TILE_SIZE, TILE_STEP, TILE_VERTICES};

    #[test]
    fn the_lever_reads_on_and_nothing_else() {
        for on in ["1", "on", " ON ", "true"] {
            assert!(lever_on(Some(on)), "{on}");
        }
        for off in [None, Some(""), Some("0"), Some("off"), Some("2")] {
            assert!(!lever_on(off), "{off:?}");
        }
    }

    /// A made-up relief, built the way `mercs_terrain::Relief::tile` builds
    /// one: each vertex where `tile_vertex` puts it, in `i64`, and its height
    /// the function's there.
    struct Function;

    fn height(x: f64, z: f64) -> f64 {
        let h = (x * 0.000_37).sin() * 900.0 + (z * 0.000_81).cos() * 400.0 - 300.0;
        // Flat where the made-up mask holds it, as a structure's would.
        if h < 0.0 { 0.0 } else { h }
    }

    impl ReliefSource for Function {
        fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
            let mut out = Vec::new();
            for j in 0..TILE_VERTICES as i64 {
                for i in 0..TILE_VERTICES as i64 {
                    let x = (tx * TILE_SIZE + i * TILE_STEP) as f64;
                    let z = (tz * TILE_SIZE + j * TILE_STEP) as f64;
                    out.push(height(x, z));
                }
            }
            out
        }

        fn bound(&self) -> f64 {
            1_300.0
        }
    }

    /// **The finest level is the simulation's tile**: its vertices where
    /// the simulation's are, their heights rounded as the simulation rounds
    /// them, and its flat cells the simulation's flat cells.
    #[test]
    fn the_finest_level_is_the_simulations_tile_to_the_bit() {
        let field = ReliefField::new(Arc::new(Function));
        let (mut raised, mut flat) = (0, 0);
        for (tx, tz) in [(0, 0), (25, -4), (-3, 7), (100, 100), (-90, -61)] {
            let drawn = terrain_tiles::heights(TileId { level: 0, tx, tz }, height);
            let simulated = field.tile(tx, tz);
            for j in 0..TILE_VERTICES {
                for i in 0..TILE_VERTICES {
                    assert_eq!(
                        drawn[j * TILE_VERTICES + i].to_bits(),
                        simulated.height(i, j).to_bits(),
                        "tile {tx},{tz} vertex {i},{j}"
                    );
                }
            }
            let (indices, count) = crate::hardware::terrain::cell_indices(&drawn, 0, [0; 4]);
            assert_eq!(
                count / 3,
                simulated.triangles(tx, tz).len(),
                "tile {tx},{tz}"
            );
            raised += count / 6;
            flat += (indices.len() - count) / 6;
        }
        assert!(raised > 0 && flat > 0, "{raised} raised, {flat} flat");
    }

    #[test]
    fn keys_differ_by_view_and_tile() {
        let a = TileId {
            level: 0,
            tx: 1,
            tz: 2,
        };
        let b = TileId { tx: 2, tz: 1, ..a };
        let c = TileId { level: 1, ..a };
        let keys = [key(0, a), key(0, b), key(0, c), key(1, a)];
        for (i, x) in keys.iter().enumerate() {
            for y in &keys[i + 1..] {
                assert_ne!(x, y);
            }
        }
    }

    /// **`sig2scn1`'s relief as the view draws it is the simulation's**, at
    /// strength 1 and 5: every level-0 tile within the view's reach of the
    /// player's spawn, from the relief the mission was given, against the
    /// tile the simulation's support builds from it, to the bit, with the
    /// same raised cells. Prints the census.
    #[test]
    #[ignore = "needs original MW2.PRJ"]
    fn sig2scn1s_relief_in_the_view_is_the_simulations() {
        let archive =
            mercs_shell::Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let bytes = archive.bytes();
        let resources = crate::assembly::bwd_resources(bytes);
        let closure = crate::assembly::closure_of(&resources, "sig2scn1");
        for strength in [1.0f32, 5.0] {
            let groups = mercs_assets::groups::assemble(&closure, |_| None);
            let mut stand_ins = crate::stand_ins(&crate::campaign::flight_rules(None));
            stand_ins.ground_relief = true;
            let (mut runtime, report) =
                crate::assembly::assemble(bytes, &closure, &groups, &crate::catalog, stand_ins)
                    .expect("sig2scn1 assembles");
            let world = mercs_app::world::assemble(bytes, &closure);
            world.install(&mut runtime, &report.statics);
            let names = closure.iter().map(|(name, _)| name.as_str());
            let (installed, shared) = mercs_app::relief_install::install_sharing(
                &world,
                &mut runtime,
                "sig2scn1",
                names,
                strength,
            )
            .expect("the relief goes under sig2scn1");
            let view = ReliefView::new(shared);
            let field = runtime
                .support
                .relief()
                .expect("the support reads it")
                .clone();
            let spawn = runtime.pilots[0].mech.position;
            let (x, z) = (f64::from(spawn.x), f64::from(spawn.z));
            let (mut tiles, mut raised, mut flat) = (0, 0, 0);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            let mut highest = (0.0, 0.0);
            for selected in terrain_tiles::select(x, z, REACH) {
                let id = selected.id;
                if id.level != 0 {
                    continue;
                }
                let drawn = view.heights(id);
                let simulated = field.tile(id.tx, id.tz);
                for j in 0..TILE_VERTICES {
                    for i in 0..TILE_VERTICES {
                        let h = drawn[j * TILE_VERTICES + i];
                        assert_eq!(
                            h.to_bits(),
                            simulated.height(i, j).to_bits(),
                            "strength {strength}: tile {},{} vertex {i},{j}",
                            id.tx,
                            id.tz
                        );
                        low = low.min(h);
                        if h > high {
                            high = h;
                            let (vx, vz) = id.vertex(i as i64, j as i64);
                            highest = (vx - x, vz - z);
                        }
                    }
                }
                let (indices, count) = crate::hardware::terrain::cell_indices(&drawn, 0, [0; 4]);
                assert_eq!(count / 6, simulated.cells());
                tiles += 1;
                raised += count / 6;
                flat += (indices.len() - count) / 6;
            }
            println!(
                "{installed}\nsig2scn1 at strength {strength}: {tiles} level-0 tiles within {:.0} m of the spawn, {raised} raised cells and {flat} flat, heights {:.0} to {:.0} units (the highest {:.0} m along x and {:.0} m along z from the spawn), every one the simulation's",
                REACH / 100.0,
                low,
                high,
                highest.0 / 100.0,
                highest.1 / 100.0,
            );
            assert!(tiles > 200 && raised > 0, "{tiles} tiles, {raised} raised");
        }
    }
}
