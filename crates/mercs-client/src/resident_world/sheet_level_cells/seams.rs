//! **L12's seam check over the real packages**: every remade sheet's cells
//! meet edge for edge at every pair of levels, a cell's border never moves
//! in a morph, and the levels leave the collision as it was.
//!
//! Ignored: they read the packages. `MERCS_WORLD_ASSETS_DIR` names the
//! packages with sidecars; `MERCS_L12_SOURCE_DIR` the packages they were
//! built from (L10's); `MERCS_L12_SEAM_CONTROL_DIR`, optional, a folder of
//! sidecars built before L12 (W5b's sig2 canyon), which must fail the check.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::world_assets::sheet_lod::{self, Level};
use crate::world_assets::{self, Package, Primitive};

type Key = [u32; 3];
type Edge = (Key, Key);
type Borders = BTreeMap<u8, HashSet<Edge>>;

fn key(p: [f32; 3]) -> Key {
    p.map(|v| if v == 0.0 { 0 } else { v.to_bits() })
}

/// Each cell's border at `level`, by position over all the block's
/// primitives: the edges its triangles use an odd number of times.
fn borders(primitives: &[Primitive], levels: &[Vec<Level>], level: usize) -> Borders {
    let mut counts: BTreeMap<u8, HashMap<Edge, u32>> = BTreeMap::new();
    for (primitive, levels) in primitives.iter().zip(levels) {
        let l = &levels[level];
        for (t, &cell) in l.triangles.iter().zip(&l.cells) {
            let edges = counts.entry(cell).or_default();
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (
                    key(primitive.positions[a as usize]),
                    key(primitive.positions[b as usize]),
                );
                *edges
                    .entry(if a <= b { (a, b) } else { (b, a) })
                    .or_default() += 1;
            }
        }
    }
    counts
        .into_iter()
        .map(|(cell, edges)| {
            (
                cell,
                edges
                    .into_iter()
                    .filter(|(_, n)| n % 2 == 1)
                    .map(|(e, _)| e)
                    .collect(),
            )
        })
        .collect()
}

/// What the check found over one folder's sheets.
#[derive(Debug, Default)]
struct Found {
    sheets: usize,
    pinned: usize,
    blocks: usize,
    cells: usize,
    pairs: usize,
    level_pairs: usize,
    shared_edges: usize,
    /// Edges two neighbouring cells share at the full level that one of
    /// them does not draw at some pair of levels.
    open: usize,
    /// Edges a cell's border has at a level that its full level's does not.
    strays: usize,
    /// Vertices on a cell's border that a level's morph moves.
    moving: usize,
}

fn sheets(root: &Path) -> Vec<Package> {
    world_assets::package_dirs(&[root.to_path_buf()])
        .into_iter()
        .filter(|d| d.join("sheet-lod.bin").is_file())
        .map(|d| {
            let mut package = world_assets::read_package(&d).expect("a package");
            package.lods = Some(sheet_lod::read(&package).expect("its levels read"));
            package
        })
        .collect()
}

fn check(root: &Path) -> Found {
    let mut found = Found::default();
    for package in sheets(root) {
        found.sheets += 1;
        let lods = package.lods.as_ref().unwrap();
        if lods.values().flatten().flatten().all(|l| l.own_cells) {
            found.pinned += 1;
        }
        for (block, primitives) in &package.blocks {
            let levels = &lods[block];
            found.blocks += 1;
            let b: Vec<Borders> = (0..3).map(|l| borders(primitives, levels, l)).collect();
            found.cells += b[0].len();
            for (level, here) in b.iter().enumerate() {
                for (cell, edges) in here {
                    let full = b[0].get(cell);
                    found.strays += edges
                        .iter()
                        .filter(|e| !full.is_some_and(|f| f.contains(e)))
                        .count();
                }
                // A border vertex's morph target at this level.
                if level < 2 {
                    let on: HashSet<Key> = b[0]
                        .values()
                        .flatten()
                        .flat_map(|(a, b)| [*a, *b])
                        .collect();
                    for (primitive, levels) in primitives.iter().zip(levels) {
                        found.moving += primitive
                            .positions
                            .iter()
                            .enumerate()
                            .filter(|(v, p)| {
                                on.contains(&key(**p)) && levels[level].targets[*v] as usize != *v
                            })
                            .count();
                    }
                }
            }
            let cells: Vec<u8> = b[0].keys().copied().collect();
            for (i, &a) in cells.iter().enumerate() {
                for &c in &cells[i + 1..] {
                    let shared: Vec<&Edge> = b[0][&a].intersection(&b[0][&c]).collect();
                    if shared.is_empty() {
                        continue;
                    }
                    found.pairs += 1;
                    found.shared_edges += shared.len();
                    for la in 0..3 {
                        for lc in 0..3 {
                            found.level_pairs += 1;
                            let (ea, ec) = (b[la].get(&a), b[lc].get(&c));
                            found.open += shared
                                .iter()
                                .filter(|e| {
                                    !(ea.is_some_and(|s| s.contains(**e))
                                        && ec.is_some_and(|s| s.contains(**e)))
                                })
                                .count();
                        }
                    }
                }
            }
        }
    }
    found
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var(name).ok().map(PathBuf::from)
}

/// Whether L12's sidecars are named for checking: `MERCS_L12_SOURCE_DIR`, the
/// packages they were built from. The archive run (every ignored test) names
/// the flown packages, which carry no L12 sidecar until they are built, so
/// these checks wait for that folder rather than fail on its absence.
fn sidecars_named(test: &str) -> bool {
    let named = env_dir("MERCS_L12_SOURCE_DIR").is_some();
    if !named {
        println!("l12 seams: {test}: MERCS_L12_SOURCE_DIR unset, no L12 sidecars to check");
    }
    named
}

/// **No open edge between cells at any pair of levels**, over every sheet's
/// cells and levels; and the control, sidecars built before the cells'
/// borders were pinned, opens edges.
#[test]
#[ignore = "needs the remade sheets with L12's sidecars; set MERCS_WORLD_ASSETS_DIR and MERCS_L12_SOURCE_DIR (and MERCS_L12_SEAM_CONTROL_DIR for the control)"]
fn every_sheets_cells_meet_at_every_pair_of_levels() {
    if !sidecars_named("every_sheets_cells_meet_at_every_pair_of_levels") {
        return;
    }
    let root = env_dir(world_assets::DIR_LEVER).expect("MERCS_WORLD_ASSETS_DIR");
    let found = check(&root);
    println!("l12 seams: {}: {found:?}", root.display());
    assert!(
        found.sheets > 0,
        "no sheet with levels under {}",
        root.display()
    );
    assert_eq!(
        found.pinned, found.sheets,
        "every sidecar pins its cells' borders"
    );
    assert!(
        found.pairs > 0 && found.shared_edges > 0,
        "neighbouring cells found"
    );
    assert_eq!(
        (found.open, found.strays, found.moving),
        (0, 0, 0),
        "no open edge, no stray border edge, no border vertex moved"
    );
    if let Some(control) = env_dir("MERCS_L12_SEAM_CONTROL_DIR") {
        let control_found = check(&control);
        println!(
            "l12 seams: control {}: {control_found:?}",
            control.display()
        );
        assert!(control_found.sheets > 0 && control_found.pinned == 0);
        assert!(
            control_found.open > 0 && control_found.moving > 0,
            "the control's cells open at different levels"
        );
    }
}

/// **The levels are drawn only**: every package's `model.glb` is its
/// source's byte for byte, and its collision triangles and digest, read as
/// the flight reads them, are the source's, with the levels loaded or not.
#[test]
#[ignore = "needs the remade sheets with L12's sidecars and their source; set MERCS_WORLD_ASSETS_DIR and MERCS_L12_SOURCE_DIR"]
fn the_levels_leave_the_collision_as_it_was() {
    if !sidecars_named("the_levels_leave_the_collision_as_it_was") {
        return;
    }
    let root = env_dir(world_assets::DIR_LEVER).expect("MERCS_WORLD_ASSETS_DIR");
    let source = env_dir("MERCS_L12_SOURCE_DIR").expect("MERCS_L12_SOURCE_DIR");
    let (mut compared, mut levelled_count) = (0, 0);
    for dir in world_assets::package_dirs(std::slice::from_ref(&root)) {
        let name = dir.file_name().unwrap();
        let from = source.join(name);
        assert_eq!(
            std::fs::read(dir.join("model.glb")).unwrap(),
            std::fs::read(from.join("model.glb")).unwrap(),
            "{name:?}'s model.glb is its source's"
        );
        let built = world_assets::read_package(&dir).unwrap();
        let original = world_assets::read_package(&from).unwrap();
        let mut levelled = built.clone();
        if dir.join("sheet-lod.bin").is_file() {
            levelled.lods = Some(sheet_lod::read(&built).expect("its levels read"));
            levelled_count += 1;
        }
        let collision = crate::sheet_collision::triangles_of(&original);
        for package in [&built, &levelled] {
            let triangles = crate::sheet_collision::triangles_of(package);
            assert_eq!(triangles, collision, "{name:?}'s collision triangles");
            assert_eq!(triangles.digest(), collision.digest());
        }
        assert_eq!(levelled.blocks, original.blocks);
        compared += 1;
    }
    println!(
        "l12 collision: {compared} packages ({levelled_count} with levels), model.glb and collision as their source's"
    );
    assert!(compared > 0 && levelled_count > 0);
}
